from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from datetime import datetime, timezone
from hashlib import sha256
from ipaddress import ip_address
from pathlib import Path
import gzip
import json
import os
import re
import shutil
import stat
import subprocess
import sys
import tempfile
from uuid import uuid4


IMAGE_REPOSITORY = "docker.io/library/i-cast-fireball-web"
PROJECT_DIRECTORY = Path(__file__).resolve().parents[1]
HELM_DIRECTORY = PROJECT_DIRECTORY / "helm"
MANIFEST_DIGEST = re.compile(r"sha256:[0-9a-f]{64}")
LOADER_IMAGE = "ghcr.io/nginx/nginx-unprivileged:stable-alpine-slim"
IMPORT_DIRECTORY = "/var/lib/rancher/k3s/agent/images"
CONTAINER_SECURITY = {"allowPrivilegeEscalation": False, "capabilities": {"drop": ["ALL"]}}
UPLOAD_ARCHIVE = r"""
stage=$(mktemp -d /images/.icf-upload.XXXXXX)
trap 'rm -rf "$stage"' EXIT
cat > "$stage/image.tar.gz"
printf '%s  %s\n' "$2" "$stage/image.tar.gz" | sha256sum -c -
mv "$stage/image.tar.gz" "$1"
"""


def kubectl(context, *args, **kwargs):
    return subprocess.run(
        ["kubectl", "--context", context, "--namespace", "default", *args],
        check=True, **kwargs,
    )


def get_json(context, *args):
    result = kubectl(context, "get", *args, "-o", "json", "--request-timeout=10s", stdout=subprocess.PIPE)
    return json.loads(result.stdout)


def find_nodes(context, addresses):
    nodes = get_json(context, "nodes")["items"]
    selected = {}
    for address in addresses:
        matches = [node for node in nodes if any(
            entry["type"] in ("InternalIP", "ExternalIP") and ip_address(entry["address"]) == address
            for entry in node["status"].get("addresses", [])
        )]
        if len(matches) != 1:
            raise ValueError(f"{address} must match exactly one node in context {context}")
        node = matches[0]
        name = node["metadata"]["name"]
        if not any(c["type"] == "Ready" and c["status"] == "True" for c in node["status"].get("conditions", [])):
            raise ValueError(f"Node {name} ({address}) is not Ready")
        selected[name] = node["status"]["nodeInfo"]

    platforms = {f'{info["operatingSystem"]}/{info["architecture"]}' for info in selected.values()}
    if len(platforms) != 1 or not all(platform.startswith("linux/") for platform in platforms):
        raise ValueError("Specify Linux nodes that share one CPU architecture")
    return tuple(selected), platforms.pop()


@contextmanager
def temporary_pod(context, name, node, containers, volumes=()):
    manifest = {
        "apiVersion": "v1",
        "kind": "Pod",
        "metadata": {"name": name, "labels": {"app.kubernetes.io/name": "icf-image-import"}},
        "spec": {
            "nodeName": node,
            "restartPolicy": "Never",
            "automountServiceAccountToken": False,
            "terminationGracePeriodSeconds": 2,
            "securityContext": {"seccompProfile": {"type": "RuntimeDefault"}},
            "containers": containers,
            "volumes": list(volumes),
        },
    }
    kubectl(context, "create", "-f", "-", input=json.dumps(manifest).encode())
    try:
        kubectl(context, "wait", "--for=condition=Ready", f"pod/{name}", "--timeout=60s")
        yield
    finally:
        kubectl(context, "delete", "pod", name, "--ignore-not-found", "--timeout=25s")


def web_container(image):
    return {
        "name": "sws",
        "image": image,
        "imagePullPolicy": "Never",
        "securityContext": dict(CONTAINER_SECURITY, runAsNonRoot=True, runAsUser=1000),
        "readinessProbe": {"httpGet": {"path": "/theog/index.html", "port": 8080}, "periodSeconds": 2},
    }


def verify_images(context, name, node, images):
    containers = [web_container(images[0]), {
        "name": "versioned",
        "image": images[1],
        "imagePullPolicy": "Never",
        "securityContext": dict(CONTAINER_SECURITY, runAsNonRoot=True, runAsUser=1000),
        "command": ["/bin/sh", "-c", "exec sleep 300"],
    }]
    with temporary_pod(context, name, node, containers):
        statuses = get_json(context, "pod", name)["status"]["containerStatuses"]
        image_ids = [status["imageID"].rpartition("@") for status in statuses]
        if any(not separator or not MANIFEST_DIGEST.fullmatch(digest) for _, separator, digest in image_ids):
            raise RuntimeError(f"Node {node} did not report a SHA-256 image manifest digest")
        digests = {digest for _, _, digest in image_ids}
        if len(digests) != 1:
            return None
        digest, = digests

    # Check that the exact reference Helm will use can start from the node's cache.
    reference = f"{IMAGE_REPOSITORY}@{digest}"
    with temporary_pod(context, f"{name}-digest", node, [web_container(reference)]):
        return digest


def load_node(context, node, run_name, images, archive, checksum):
    loader = f"icf-load-{run_name}"
    remote_archive = f"/images/{archive.name}"
    containers = [{
        "name": "loader",
        "image": LOADER_IMAGE,
        "imagePullPolicy": "IfNotPresent",
        "command": ["/bin/sh", "-c", "exec sleep 500"],
        "securityContext": dict(CONTAINER_SECURITY, runAsUser=0),
        "volumeMounts": [{"name": "import", "mountPath": "/images"}],
    }]
    volumes = [{"name": "import", "hostPath": {"path": IMPORT_DIRECTORY, "type": "DirectoryOrCreate"}}]

    with temporary_pod(context, loader, node, containers, volumes):
        try:
            print(f"Importing the image on {node}", flush=True)
            with archive.open("rb") as content:
                kubectl(context, "exec", "-i", loader, "--", "/bin/sh", "-eu", "-c",
                        UPLOAD_ARCHIVE, "sh", remote_archive, checksum, stdin=content)

            # A pod can start from the previous latest tag while K3s updates its image store.
            for attempt in range(2):
                digest = verify_images(context, f"icf-verify-{run_name}-{attempt}", node, images)
                if digest:
                    print(f"Verified both image tags and the manifest digest on {node} ({digest})", flush=True)
                    return digest
            raise RuntimeError(f"The latest and versioned tags differ on {node}")
        finally:
            kubectl(context, "exec", loader, "--", "rm", "-f", remote_archive)


def save_images(images, archive):
    digest = sha256()
    with subprocess.Popen(["docker", "image", "save", *images], stdout=subprocess.PIPE) as docker:
        with gzip.open(archive, "wb", compresslevel=1) as compressed:
            shutil.copyfileobj(docker.stdout, compressed)
        if docker.wait():
            raise RuntimeError("docker image save failed")
    with archive.open("rb") as content:
        for block in iter(lambda: content.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def set_image_digest(values, digest):
    if not MANIFEST_DIGEST.fullmatch(digest):
        raise ValueError("Expected a SHA-256 image manifest digest")

    def replace(match):
        line = match.group()
        spacing = line[len(line.rstrip(" \t")):]
        return f'imageDigest: "{digest}"{spacing}'

    original = values.read_bytes().decode("utf-8")
    updated, count = re.subn(r"(?m)^imageDigest:[^#\r\n]*", replace, original)
    if count != 1:
        raise ValueError(f"Expected exactly one imageDigest field in {values}")
    if updated == original:
        return

    descriptor, path = tempfile.mkstemp(prefix=".values-", dir=values.parent)
    staged = Path(path)
    try:
        with os.fdopen(descriptor, "wb") as file:
            file.write(updated.encode("utf-8"))
        staged.chmod(stat.S_IMODE(values.stat().st_mode))
        staged.replace(values)
    finally:
        staged.unlink(missing_ok=True)


def main(arguments):
    if not arguments:
        raise ValueError("Provide at least one K3s node IP address")
    addresses = [ip_address(argument) for argument in arguments]
    context = subprocess.check_output(["kubectl", "config", "current-context"], text=True).strip()
    nodes, platform = find_nodes(context, addresses)
    print(f"Building for {platform} on context {context} with nodes {', '.join(nodes)}", flush=True)

    tag = f"{datetime.now(timezone.utc):%Y%m%d%H%M%S}-{uuid4().hex[:6]}"
    latest = f"{IMAGE_REPOSITORY}:latest"
    versioned = f"{IMAGE_REPOSITORY}:{tag}"
    images = (latest, versioned)
    subprocess.run(["just", "build-web"], cwd=PROJECT_DIRECTORY, check=True)
    subprocess.run([
        "docker", "buildx", "bake", "--load", "--set", f"web.platform={platform}",
        "--set", f"web.tags+={latest}", "web",
    ], env=dict(os.environ, WEB_IMAGE=versioned), cwd=PROJECT_DIRECTORY, check=True)

    with tempfile.TemporaryDirectory(prefix="icf-web-push-") as directory:
        archive = Path(directory) / f"i-cast-fireball-web-{tag}.tar.gz"
        checksum = save_images(images, archive)
        with ThreadPoolExecutor(max_workers=min(4, len(nodes))) as pool:
            jobs = [pool.submit(load_node, context, node, f"{tag}-{index}", images, archive, checksum)
                    for index, node in enumerate(nodes)]
            digests = {job.result() for job in jobs}
        if len(digests) != 1:
            raise RuntimeError("The nodes reported different image digests")
    digest, = digests
    print(f"Loaded {versioned} ({digest})", flush=True)
    set_image_digest(HELM_DIRECTORY / "i-cast-fireball-web" / "values.yaml", digest)
    subprocess.run(["helmfile", "apply", "--kube-context", context, "--wait"],
                   cwd=HELM_DIRECTORY, check=True)


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except (OSError, ValueError, RuntimeError, subprocess.CalledProcessError) as error:
        raise SystemExit(str(error)) from None
