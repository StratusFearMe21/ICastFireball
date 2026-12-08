build-web:
    cd i-cast-fireball && trunk build --release --locked --public-url /theog/ --dist ../dist/web

# Import the web image on the given K3s nodes and deploy it in the current context.
[positional-arguments]
push-web +node_ips:
    python3 scripts/push_web.py "$@"

# Build both desktop release archives in dist/.
package: package-windows package-linux

package-windows:
    sh scripts/package.sh windows

package-linux:
    sh scripts/package.sh linux
