#!/bin/bash
# Makes the package for Arch Linux out of what `tauri build --bundles pacman` wrote, installs it and starts the app.
# Runs as root in a clean Arch Linux: arch-package.sh <folder with the PKGBUILD> <folder for the package>
set -euo pipefail
from=$1 to=$2
pacman -Syu --noconfirm --needed base-devel dbus xorg-server-xvfb >/dev/null
useradd --create-home builder
work=$(runuser -u builder -- mktemp -d)
cp "$from"/PKGBUILD "$from"/*.tar.gz "$work"
chown -R builder "$work"
cd "$work"
# What the app needs is installed with the package, below.
runuser -u builder -- makepkg --nodeps
package=$(ls -- *.pkg.tar.zst)
pacman -U --noconfirm "$package"
pacman -Qlp "$package"

if ldd /usr/bin/kobo-bifrost-reports | grep "not found"; then
  echo "The package does not name everything the app needs" >&2
  exit 1
fi
# Still running when its time is up: it started.
ended=0
runuser -u builder -- dbus-run-session -- timeout 20 xvfb-run --auto-servernum kobo-bifrost-reports || ended=$?
if [ "$ended" != 124 ]; then
  echo "The app ended with $ended" >&2
  exit 1
fi
cp "$package" "$to"
