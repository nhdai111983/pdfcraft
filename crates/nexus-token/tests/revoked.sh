#!/usr/bin/env bash
# Asks an authority made with OpenSSL, on this computer, about a good and a revoked certificate:
# by OCSP and by its revocation list. Needs openssl and python3; stays in a temporary folder.
set -euo pipefail
cd "$(dirname "$0")/../../.."
work="$(mktemp -d)"
pids=()
trap 'for p in "${pids[@]}"; do kill "$p" 2> /dev/null || true; done; rm -rf "$work"' EXIT
free() { python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'; }
web="$(free)"
ocsp="$(free)"
cat > "$work/ca.cnf" <<CNF
[ca]
default_ca = d
[d]
dir = $work
database = $work/index.txt
serial = $work/serial
crlnumber = $work/crlnumber
new_certs_dir = $work
certificate = $work/ca.pem
private_key = $work/ca.key
default_md = sha256
default_days = 30
default_crl_days = 7
policy = p
x509_extensions = leaf
[p]
commonName = supplied
[leaf]
keyUsage = critical,digitalSignature,nonRepudiation
authorityInfoAccess = OCSP;URI:http://127.0.0.1:$ocsp, caIssuers;URI:http://127.0.0.1:$web/ca.der
crlDistributionPoints = URI:http://127.0.0.1:$web/ca.crl
CNF
touch "$work/index.txt"
echo 1001 > "$work/serial"
echo 01 > "$work/crlnumber"
openssl req -x509 -newkey rsa:2048 -nodes -keyout "$work/ca.key" -out "$work/ca.pem" -days 30 -subj "/CN=Test CA" 2> /dev/null
openssl x509 -in "$work/ca.pem" -outform DER -out "$work/ca.der"
for name in good bad; do
  openssl req -newkey rsa:2048 -nodes -keyout "$work/$name.key" -out "$work/$name.csr" -subj "/CN=$name" 2> /dev/null
  openssl ca -batch -config "$work/ca.cnf" -in "$work/$name.csr" -out "$work/$name.pem" -notext 2> /dev/null
done
openssl ca -config "$work/ca.cnf" -revoke "$work/bad.pem" 2> /dev/null
openssl ca -config "$work/ca.cnf" -gencrl -out "$work/crl.pem" 2> /dev/null
openssl crl -in "$work/crl.pem" -outform DER -out "$work/ca.crl"
python3 -m http.server "$web" --bind 127.0.0.1 --directory "$work" 2> /dev/null &
pids+=($!)
openssl ocsp -index "$work/index.txt" -port "$ocsp" -rsigner "$work/ca.pem" -rkey "$work/ca.key" -CA "$work/ca.pem" -nmin 5 > /dev/null 2>&1 &
pids+=($!)
for _ in $(seq 50); do (exec 3<> "/dev/tcp/127.0.0.1/$web") 2> /dev/null && break; sleep 0.1; done
# The responder serves one connection at a time and waits on an empty one, so it isn't probed.
sleep 1
NEXUS_CA_DIR="$work" "${1:-cargo}" test -p pdfcraft-nexus-token --lib openssl_is_understood -- --ignored
