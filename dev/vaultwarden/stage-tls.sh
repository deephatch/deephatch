#!/bin/sh
# Stage certificates into the isolated fixture volume without a host bind mount.
set -eu

compose=dev/vaultwarden/compose.json
project=deephatch-vaultwarden-fixture
volume=${project}_tls
tls="${HOME:?Set HOME}/.local/state/deephatch/vaultwarden/tls"
sh dev/vaultwarden/create-tls.sh
image=$(docker compose -p "$project" -f "$compose" config --images)
docker compose -p "$project" -f "$compose" create --no-build
actual=$(docker volume inspect --format '{{index .Labels "com.docker.compose.project"}}' "$volume")
test "$actual" = "$project"
# Use a short-lived, networkless container; only the fixture TLS volume is writable.
tar --format=ustar -C "$tls" -cf - ca.crt server.crt server.key | docker run --rm -i \
    --network none --read-only --cap-drop ALL --security-opt no-new-privileges:true \
    --mount "type=volume,src=$volume,dst=/tls,volume-nocopy" \
    --entrypoint tar "$image" -xf - --no-same-owner -C /tls
