#!/usr/bin/env bash
# Installs a package of the app in a clean container and opens the app there, on a screen without a monitor.
# Usage: check-package.sh PACKAGE IMAGE. The program for containers is `docker`, or the one in CONTAINER.
set -euo pipefail

package=$(realpath "$1")
image=$2
here=$(dirname "$(realpath "$0")")
kind=${package##*.}

# Only the package and the tools of the check are named, and nothing that a package only recommends is installed.
# So the window opens only when the package asks for all the libraries that it needs.
case "$kind" in
  deb) install='apt-get update --quiet=2 && DEBIAN_FRONTEND=noninteractive apt-get install --yes --quiet=2 --no-install-recommends /package/app.deb xvfb x11-utils desktop-file-utils' ;;
  rpm) install='dnf install --assumeyes --quiet --setopt=install_weak_deps=False /package/app.rpm xorg-x11-server-Xvfb xwininfo xprop desktop-file-utils' ;;
  *)
    echo "Not a package for Linux: $package" >&2
    exit 2
    ;;
esac

"${CONTAINER:-docker}" run --rm \
  --volume "$package:/package/app.$kind:ro" \
  --volume "$here/open-installed.sh:/package/open-installed.sh:ro" \
  "$image" bash -c "$install && bash /package/open-installed.sh"
