# I Cast Fireball web chart

The chart serves the original game at `https://icastfireball.fun/theog/` by default. Its HTTPRoute matches the `/theog` path prefix and forwards it intact to Static Web Server on port 8080. The container serves the WASM, JavaScript and game assets under that directory and negotiates Brotli or gzip for precompressed files.

## Deploy to K3s

From the repository root, run the following with the IPs of all nodes eligible to run the game in the current kubectl context.

```sh
just push-web NODE_IP [NODE_IP ...]
```

This uses Trunk, Docker Buildx, Python 3, kubectl and Helmfile with the Helm diff plugin. The nodes must share a Linux architecture and support live image imports from the K3s images directory. The script builds the image, verifies its digest on each node, pins it in `values.yaml`, and applies the `i-cast-fireball` release in `icastfireball-online`.

## Publish to a registry

Run from the repository root with a registry and tag your cluster can pull.

```sh
IMAGE=registry.example.com/games/i-cast-fireball-web:v1
just build-web
WEB_IMAGE="$IMAGE" docker buildx bake --push web
```

## Install from a registry

The cluster needs the Gateway API CRDs, a Gateway API controller, and an existing Gateway listener that accepts HTTPRoutes from the release namespace. If you set `httpRoute.hostnames`, use a hostname that matches the listener and resolves to the Gateway.

```sh
helm upgrade --install fireball-web helm/i-cast-fireball-web \
  --namespace games --create-namespace \
  --set-string image="$IMAGE" \
  --set-string imageDigest= \
  --set-string httpRoute.parentRef.name=public-gateway \
  --set-string httpRoute.parentRef.namespace=gateway-system \
  --set-string httpRoute.parentRef.sectionName=https \
  --set-string 'httpRoute.hostnames[0]=fireball.example.com'
```

Set `imageDigest` to a SHA-256 manifest digest to select a specific build. Omit `httpRoute.parentRef.namespace` when the Gateway is in the release namespace. For a private registry, set `imagePullSecrets` to a list of secret references in the release namespace.

Check the route for `Accepted=True` and `ResolvedRefs=True` under the configured parent.

```sh
kubectl -n games describe httproute fireball-web
```
