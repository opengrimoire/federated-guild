#!/usr/bin/env bash
# Installs a package of the app in a clean container and opens the app there, on a screen without a monitor.
# Usage: check-package.sh PACKAGE IMAGE. The program for containers is `docker`, or the one in CONTAINER.
set -euo pipefail

package=$(realpath "$1")
image=$2
here=$(dirname "$(realpath "$0")")
kind=${package##*.}

# Nothing that a package only recommends is installed. The package comes first and alone, so that its own list of libraries is checked.
# The tools of the check come after that, because they bring libraries too.
case "$kind" in
  deb)
    apt='DEBIAN_FRONTEND=noninteractive apt-get install --yes --quiet=2 --no-install-recommends'
    app="apt-get update --quiet=2 && $apt /package/app.deb"
    tools="$apt xvfb x11-utils desktop-file-utils"
    ;;
  rpm)
    dnf='dnf install --assumeyes --quiet --setopt=install_weak_deps=False'
    app="$dnf /package/app.rpm"
    tools="$dnf xorg-x11-server-Xvfb xwininfo xprop desktop-file-utils"
    ;;
  *)
    echo "Not a package for Linux: $package" >&2
    exit 2
    ;;
esac

"${CONTAINER:-docker}" run --rm \
  --volume "$package:/package/app.$kind:ro" \
  --volume "$here/check-libraries.sh:/package/check-libraries.sh:ro" \
  --volume "$here/open-installed.sh:/package/open-installed.sh:ro" \
  "$image" bash -c "$app && bash /package/check-libraries.sh && $tools && bash /package/open-installed.sh"
