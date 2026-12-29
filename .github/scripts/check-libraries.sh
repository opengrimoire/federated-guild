#!/usr/bin/env bash
# Runs inside the container of check-package.sh while only the package is installed: the libraries of the program are there.
# The tools that open the app later bring libraries of their own, which would hide a library that the package forgot.
set -euo pipefail

program=/usr/bin/federated-guild
# The program opens these while it runs, so the file of the program does not name them.
# `tools/xtask/src/package.rs` has the same list for the packages.
opened="libwayland-client.so.0 libwayland-egl.so.1 libvulkan.so.1 libEGL.so.1"

linked=$(ldd "$program")
if grep --quiet "not found" <<<"$linked"; then
  echo "The package does not ask for a library that the program links:" >&2
  grep "not found" <<<"$linked" >&2
  exit 1
fi
known=$(ldconfig --print-cache)
for library in $opened; do
  if ! grep --quiet --fixed-strings "$library " <<<"$known"; then
    echo "The package does not ask for $library, which the program opens." >&2
    exit 1
  fi
done
echo "ok: the libraries of the package"
