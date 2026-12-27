#!/usr/bin/env bash
# Signs with a software token (SoftHSM 2, run as a program of its own) and has OpenSSL check it.
# Needs softhsm2, opensc (pkcs11-tool) and openssl. Everything stays in a temporary folder.
set -euo pipefail
cd "$(dirname "$0")/../../.."
driver="${NEXUS_TOKEN_DRIVER:-/usr/lib/softhsm/libsofthsm2.so}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/tokens"
printf 'directories.tokendir = %s/tokens\nobjectstore.backend = file\nlog.level = ERROR\n' "$work" > "$work/conf"
export SOFTHSM2_CONF="$work/conf"
softhsm2-util --init-token --free --label Thu --pin 123456 --so-pin 12345678 > /dev/null

openssl req -x509 -newkey rsa:2048 -nodes -keyout "$work/ca.key" -out "$work/ca.pem" -days 30 -utf8 \
  -subj "/CN=CA thử" -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=keyCertSign" 2> /dev/null
put() { # name, id, key usage, key options...
  local name="$1" id="$2" usage="$3" f="$work/$2"; shift 3
  openssl genpkey "$@" -out "$f.key" 2> /dev/null
  openssl req -new -key "$f.key" -utf8 -subj "/CN=$name" -out "$f.csr"
  printf 'basicConstraints=CA:FALSE\nkeyUsage=critical,%s\n' "$usage" > "$f.ext"
  openssl x509 -req -in "$f.csr" -CA "$work/ca.pem" -CAkey "$work/ca.key" -days 30 -extfile "$f.ext" -out "$f.pem" 2> /dev/null
  openssl x509 -in "$f.pem" -pubkey -noout > "$f.pub"
  softhsm2-util --import "$f.key" --token Thu --label "$id" --id "$id" --pin 123456 > /dev/null
  openssl x509 -in "$f.pem" -outform DER -out "$f.der"
  pkcs11-tool --module "$driver" --token-label Thu --login --pin 123456 --write-object "$f.der" --type cert --id "$id" --label "$id" > /dev/null 2>&1
}
put "Nguyễn Văn An" 01 digitalSignature,nonRepudiation -algorithm RSA -pkeyopt rsa_keygen_bits:2048
put "Trần Thị Bình" 02 digitalSignature,nonRepudiation -algorithm EC -pkeyopt ec_paramgen_curve:P-256
put "Chỉ mã hóa" 03 keyEncipherment -algorithm RSA -pkeyopt rsa_keygen_bits:2048
openssl x509 -in "$work/ca.pem" -outform DER -out "$work/ca.der"
pkcs11-tool --module "$driver" --token-label Thu --login --pin 123456 --write-object "$work/ca.der" --type cert --id 09 --label ca > /dev/null 2>&1

export NEXUS_TOKEN_DRIVER="$driver" NEXUS_TOKEN_OUT="$work"
"${1:-cargo}" test -p pdfcraft-nexus-token --test softhsm -- --ignored
for hash in sha256 sha384; do
  openssl dgst "-$hash" -verify "$work/01.pub" -signature "$work/rsa.$hash" "$work/message"
  openssl dgst "-$hash" -verify "$work/02.pub" -signature "$work/ec.$hash" "$work/message"
done

# The whole way through the Sign dialog; Poppler's pdfsig checks the file when it is installed.
"${1:-cargo}" test -p pdfcraft-ui-egui --lib a_document_is_signed_with_a_token -- --ignored
if command -v pdfsig > /dev/null; then pdfsig -nocert "$work/signed.pdf"; fi
