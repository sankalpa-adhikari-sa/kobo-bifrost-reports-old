#!/bin/bash
# The text of a release. `release-notes.sh 0.1.0` gives what GitHub shows, `release-notes.sh 0.1.0 plain`
# what installed apps show, without marks for headings.
set -euo pipefail
version=$1
new=$(awk -v heading="## $version" '$0 == heading { on = 1; next } /^## / { on = 0 } on' "$(dirname "$0")/../CHANGELOG.md")
if [ -z "${new//[[:space:]]/}" ]; then
  echo "CHANGELOG.md says nothing about $version" >&2
  exit 1
fi
if [ "${2:-}" = plain ]; then
  sed -E 's/^#+ //' <<<"$new" | sed '/./,$!d'
  exit
fi
repo=${GITHUB_REPOSITORY:-sankalpa-adhikari-sa/kobo_xlsx_builder}
file() { echo "[$1](https://github.com/$repo/releases/download/v$version/$1)"; }
cat <<END
![An Excel file with two lists. Each column shows which question of the form goes there.](https://raw.githubusercontent.com/$repo/v$version/docs/images/set-up.webp)
$new

## Which file do I need?

| Your computer | File |
| --- | --- |
| Windows | $(file "Kobo.Excel.Builder_${version}_x64-setup.exe") |
| Mac with an Apple chip (M1 or newer) | $(file "Kobo.Excel.Builder_${version}_aarch64.dmg") |
| Mac with an Intel chip | $(file "Kobo.Excel.Builder_${version}_x64.dmg") |
| Ubuntu, Debian, Linux Mint | $(file "Kobo.Excel.Builder_${version}_amd64.deb") |
| Fedora, openSUSE | $(file "Kobo.Excel.Builder-${version}-1.x86_64.rpm") |
| Arch Linux, Manjaro, EndeavourOS, Omarchy | $(file "kobo-excel-builder-bin-${version}-1-x86_64.pkg.tar.zst") |
| Another Linux | $(file "Kobo.Excel.Builder_${version}_amd64.AppImage") |

The other files are for the updates inside the app. You do not need them.

Windows and macOS show a warning the first time, because they do not know this app yet:

- **Windows:** click **More info**, then **Run anyway**.
- **macOS:** close the message, open **System Settings**, then **Privacy & Security**, and click **Open Anyway**.

On Arch Linux, install the file with \`sudo pacman -U\` and its name.

New here? The [guide](https://github.com/$repo/blob/v$version/docs/guide.md) shows how to make your first report.
END
