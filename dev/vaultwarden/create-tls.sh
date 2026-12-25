#!/bin/sh
# Generate throwaway loopback TLS material for the synthetic fixture only.
set -eu
umask 077

state="${HOME:?Set HOME}/.local/state/deephatch/vaultwarden"
tls="$state/tls"
mkdir -p "$state"
if [ -e "$tls" ]; then
    test -r "$tls/server.key"
    openssl verify -purpose sslserver -CAfile "$tls/ca.crt" "$tls/server.crt"
    exit 0
fi

work=$(mktemp -d "$state/.tls.XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/tls"
openssl req -new -x509 -newkey rsa:2048 -sha256 -nodes -days 30 \
    -subj '/CN=DeepHatch fixture CA' \
    -addext 'basicConstraints=critical,CA:TRUE,pathlen:0' \
    -addext 'keyUsage=critical,keyCertSign,cRLSign' \
    -keyout "$work/ca.key" -out "$work/tls/ca.crt"
openssl req -new -newkey rsa:2048 -nodes -sha256 \
    -subj '/CN=127.0.0.1' -keyout "$work/tls/server.key" -out "$work/server.csr"
printf '%s\n' 'basicConstraints=critical,CA:FALSE' \
    'keyUsage=critical,digitalSignature,keyEncipherment' 'extendedKeyUsage=serverAuth' \
    'subjectAltName=IP:127.0.0.1' > "$work/server.ext"
openssl x509 -req -sha256 -days 30 -in "$work/server.csr" \
    -CA "$work/tls/ca.crt" -CAkey "$work/ca.key" -CAserial "$work/ca.srl" -CAcreateserial \
    -extfile "$work/server.ext" -out "$work/tls/server.crt"
openssl verify -purpose sslserver -CAfile "$work/tls/ca.crt" "$work/tls/server.crt"
mv "$work/tls" "$tls"
