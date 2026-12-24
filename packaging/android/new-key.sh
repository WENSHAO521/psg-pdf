#!/usr/bin/env bash
# Make the key Panopage's Android releases are signed with (docs/android.md, "The signing key").
# Once, on the owner's own computer: Android refuses an update signed with another key, so a second
# key means every user has to uninstall first.
#
#   packaging/android/new-key.sh <new folder> [--store]
#
# Writes the key and its password into the folder, which must be kept somewhere safe, and never in a
# repository. With --store it also puts them into this repository's secrets with the GitHub CLI (`gh`);
# otherwise add the three by hand (Settings ▸ Secrets and variables ▸ Actions).
#
# Needs openssl, which macOS, Linux and Git for Windows have.
set -euo pipefail
folder="${1:?usage: new-key.sh <new folder> [--store]}"
[[ ! -e "$folder" ]] || { echo "error: $folder is already there: a key in it would be lost" >&2; exit 1; }
case "${2:-}" in "" | --store) ;; *) echo "error: unknown option $2" >&2; exit 2 ;; esac
umask 077
mkdir -p "$folder"
if git -C "$folder" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  rmdir "$folder"
  echo "error: $folder is in a repository; choose a folder outside it" >&2
  exit 1
fi
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$folder"
folder="$PWD"
openssl rand -hex 24 | tr -d '\r\n' >ANDROID_KEYSTORE_PASSWORD.txt
# 20000 days: a store asks for a key that outlives the app. (Git Bash would take /CN=… for a path.)
MSYS_NO_PATHCONV=1 openssl req -x509 -newkey rsa:4096 -sha256 -days 20000 -subj "/CN=Panopage" \
  -passout file:ANDROID_KEYSTORE_PASSWORD.txt -keyout key.pem -out certificate.pem 2>/dev/null
# A copy of the password: openssl reads one file once.
cp ANDROID_KEYSTORE_PASSWORD.txt again.txt
openssl pkcs12 -export -name panopage -inkey key.pem -in certificate.pem \
  -passin file:ANDROID_KEYSTORE_PASSWORD.txt -passout file:again.txt -out panopage-android.p12
rm -f key.pem again.txt
openssl base64 -A -in panopage-android.p12 >ANDROID_KEYSTORE.txt
printf 'panopage' >ANDROID_KEY_ALIAS.txt
if [[ "${2:-}" == --store ]]; then
  cd "$root"
  for secret in ANDROID_KEYSTORE ANDROID_KEYSTORE_PASSWORD ANDROID_KEY_ALIAS; do gh secret set "$secret" <"$folder/$secret.txt"; done
  echo "The key is in this repository's secrets. Keep $folder safe: GitHub never shows a secret again."
else
  echo "Add ANDROID_KEYSTORE, ANDROID_KEYSTORE_PASSWORD and ANDROID_KEY_ALIAS as repository secrets, each with"
  echo "the contents of the file of that name in $folder. Then keep the folder safe: GitHub never shows a secret again."
fi
