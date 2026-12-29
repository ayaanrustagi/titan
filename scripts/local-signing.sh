#!/bin/sh
# Print the SHA-1 of a code signing certificate that exists only in this project, creating it once.
# macOS ties Accessibility and Screen Recording access to the signature. An ad hoc signature changes
# with every build, which loses both. The keychain stays out of the user's keychain search list.
set -eu
dir="$(cd "$(dirname "$0")/.." && pwd)/.toolchain/signing"
keychain="$dir/buadive.keychain-db"
if [ ! -f "$keychain" ]; then
    mkdir -p "$dir"
    chmod 700 "$dir"
    umask 077
    work=$(mktemp -d "$dir/new.XXXXXX")
    # A keychain that is only half set up would be taken for a finished one next time.
    trap 'rm -rf "$work"; [ -n "${ready:-}" ] || rm -f "$keychain"' EXIT
    /usr/bin/openssl rand -hex 24 > "$dir/password"
    cat > "$work/req.cnf" <<'CNF'
[req]
distinguished_name=dn
x509_extensions=ext
prompt=no
[dn]
CN=BUA Dive Local Signing
[ext]
basicConstraints=critical,CA:false
keyUsage=critical,digitalSignature
extendedKeyUsage=critical,codeSigning
CNF
    /usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -config "$work/req.cnf" \
        -keyout "$work/key.pem" -out "$dir/cert.pem" 2>/dev/null
    /usr/bin/openssl pkcs12 -export -inkey "$work/key.pem" -in "$dir/cert.pem" -out "$work/id.p12" \
        -passout "file:$dir/password"
    security create-keychain -p "$(cat "$dir/password")" "$keychain"
    security set-keychain-settings "$keychain"
    security import "$work/id.p12" -k "$keychain" -P "$(cat "$dir/password")" -T /usr/bin/codesign >/dev/null
    security set-key-partition-list -S apple-tool:,apple: -s -k "$(cat "$dir/password")" "$keychain" >/dev/null
    ready=1
fi
security unlock-keychain -p "$(cat "$dir/password")" "$keychain"
/usr/bin/openssl x509 -in "$dir/cert.pem" -noout -fingerprint -sha1 | cut -d= -f2 | tr -d :
