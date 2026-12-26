#!/usr/bin/env bash
# Signs Windows programs, if a certificate is set up (docs/signing.md):
#
#   scripts/sign-windows.sh FILE...
#
# Without TWINFRAME_SIGN_STORE this does nothing. It uses Jsign, which knows the
# services where certificates are kept today, and downloads it once. Jsign only
# runs here. It is not part of the app.
#
#   TWINFRAME_SIGN_STORE      the kind of store, such as CERTUMCLOUD or ESIGNER
#   TWINFRAME_SIGN_KEYSTORE   its name, or a file for PKCS12
#   TWINFRAME_SIGN_PASSWORD   secret
#   TWINFRAME_SIGN_KEY_PASSWORD  a second secret, which only some services need
#   TWINFRAME_SIGN_ALIAS      which certificate in it
#   TWINFRAME_SIGN_TIME       servers that confirm the time; empty for none
set -euo pipefail

if [[ -z "${TWINFRAME_SIGN_STORE:-}" ]]; then
  echo "Not signed, because no certificate is set up: $*"
  exit 0
fi

version=7.7
hash=61045bff112a523422fc0a8aa90b45c3606666608ad07b180809adc25dea4db1
tools=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/build/tools
jar=$tools/jsign-$version.jar
if [[ ! -f "$jar" ]]; then
  mkdir -p "$tools"
  curl -fsSL --retry 5 -o "$jar.part" \
    "https://github.com/ebourg/jsign/releases/download/$version/jsign-$version.jar"
  echo "$hash *$jar.part" | sha256sum --check --quiet
  mv "$jar.part" "$jar"
fi

# Java on Windows does not know the paths of Git Bash.
if command -v cygpath > /dev/null; then
  jar=$(cygpath -m "$jar")
fi
options=(--storetype "$TWINFRAME_SIGN_STORE" --alg SHA-256)
options+=(--name "TwinFrame Studio" --url https://github.com/dupadhyay3/twinframe-studio)
if [[ -n "${TWINFRAME_SIGN_KEYSTORE:-}" ]]; then
  options+=(--keystore "$TWINFRAME_SIGN_KEYSTORE")
fi
if [[ -n "${TWINFRAME_SIGN_ALIAS:-}" ]]; then
  options+=(--alias "$TWINFRAME_SIGN_ALIAS")
fi
if [[ -n "${TWINFRAME_SIGN_KEY_PASSWORD:-}" ]]; then
  options+=(--keypass env:TWINFRAME_SIGN_KEY_PASSWORD)
fi
# Without a time, the signature ends with the certificate.
time=${TWINFRAME_SIGN_TIME-http://timestamp.digicert.com,http://timestamp.sectigo.com}
if [[ -n "$time" ]]; then
  options+=(--tsaurl "$time" --tsmode RFC3161)
fi
# Jsign reads the password itself, so that no list of programs shows it.
MSYS2_ARG_CONV_EXCL='*' java -jar "$jar" sign "${options[@]}" \
  --storepass env:TWINFRAME_SIGN_PASSWORD "$@"
