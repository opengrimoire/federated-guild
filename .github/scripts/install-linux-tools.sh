#!/usr/bin/env bash
# Installs the system libraries that the build needs, uv and cargo-audit on a CI runner.
set -euo pipefail

uv_version=0.14.0
uv_sha256=5ef099434875a9c9178db4c6d058b829f9b0619aaf9258ee38dec848acc216b9
audit_version=0.22.2
audit_sha256=7fb9497f8594b389e5fce5ef9b92db08432996895b2e0c5a0167a69ed445c428

# Downloads an archive, checks its hash and puts its programs in the path.
install_archive() {
  local url=$1 sha256=$2 folder
  folder=$(mktemp -d)
  curl --fail --silent --show-error --location --output "$folder/archive.tgz" "$url"
  echo "$sha256  $folder/archive.tgz" | sha256sum --check --strict
  tar --extract --gzip --file "$folder/archive.tgz" --directory "$folder" --strip-components 1
  echo "$folder" >>"$GITHUB_PATH"
}

sudo apt-get update
sudo apt-get install --yes --no-install-recommends \
  build-essential file libasound2-dev libayatana-appindicator3-dev libfontconfig-dev librsvg2-dev libssl-dev \
  libwayland-dev libwebkit2gtk-4.1-dev libx11-xcb-dev libxdo-dev libxkbcommon-x11-dev patchelf xvfb

install_archive "https://github.com/astral-sh/uv/releases/download/$uv_version/uv-x86_64-unknown-linux-gnu.tar.gz" "$uv_sha256"
install_archive "https://github.com/rustsec/rustsec/releases/download/cargo-audit%2Fv$audit_version/cargo-audit-x86_64-unknown-linux-musl-v$audit_version.tgz" "$audit_sha256"
