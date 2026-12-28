#!/bin/sh
# Optional per-user desktop integration. Keep the extracted directory in place.
set -eu
package_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
data_dir=${XDG_DATA_HOME:-"$HOME/.local/share"}
case "$data_dir" in /*) ;; *) echo "XDG_DATA_HOME must be absolute" >&2; exit 1;; esac
mkdir -p "$HOME/.local/bin" "$data_dir/applications" "$data_dir/icons/hicolor/128x128/apps"
# Refuse to replace an unrelated executable or launcher.
for target in "$HOME/.local/bin/lumen-rune" "$data_dir/applications/lumen-rune.desktop" "$data_dir/icons/hicolor/128x128/apps/lumen-rune.png"; do
    if [ -e "$target" ] || [ -L "$target" ]; then
        echo "Already exists: $target; remove it explicitly before reinstalling." >&2
        exit 1
    fi
done
ln -s "$package_dir/lumen-rune" "$HOME/.local/bin/lumen-rune"
# Desktop Exec quoting differs from shell quoting; use a fixed launcher name.
cp "$package_dir/lumen.desktop" "$data_dir/applications/lumen-rune.desktop"
cp "$package_dir/lumen-rune.png" "$data_dir/icons/hicolor/128x128/apps/lumen-rune.png"
printf '%s\n' 'Installed for this user. Ensure ~/.local/bin is on your desktop session PATH.'
