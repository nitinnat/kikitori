#!/bin/sh
# Installs or updates Kikitori on a Mac or Linux, for this user only:   curl -fsSL <address of this file> | sh
# Removes it and keeps your data and language packs:                    curl -fsSL <address of this file> | sh -s -- --uninstall
# Add --delete-data to remove them too. KIKITORI_URL names another place holding SHA256SUMS and the app; the desktop
# workflow writes the default, its own repository's releases, into the copy it uploads.
set -eu

url=${KIKITORI_URL:-@RELEASES@}
id=com.nitinnat.kikitori
case "$(uname -s)" in
  Darwin)
    system=mac
    app="$HOME/Applications/Kikitori.app"
    data="$HOME/Library/Application Support/$id"
    # the webview's storage
    more="$HOME/Library/Caches/$id
$HOME/Library/WebKit/$id"
    other=/Applications/Kikitori.app
    ;;
  *)
    system=linux
    app="$HOME/.local/opt/kikitori"
    data="${XDG_DATA_HOME:-$HOME/.local/share}/$id"
    more="${XDG_CONFIG_HOME:-$HOME/.config}/$id
${XDG_CACHE_HOME:-$HOME/.cache}/$id"
    other=/usr/bin/kikitori
    entry="${XDG_DATA_HOME:-$HOME/.local/share}/applications/kikitori.desktop"
    ;;
esac

fail() {
  echo "Kikitori: $1" >&2
  exit 1
}

# this copy's processes; on Linux the AppImage's launcher leaves only the name in the command line
running() {
  if [ $system = mac ]; then
    pgrep -f "^$app/"
  else
    for p in /proc/[0-9]*; do
      case $(readlink "$p/exe" 2>/dev/null) in "$app"/*) echo "${p#/proc/}" ;; esac
    done
  fi
}

quit_app() {
  pids=$(running) || true
  [ -n "$pids" ] || return 0
  kill -TERM $pids 2>/dev/null || true
  for _ in $(seq 20); do
    [ -n "$(running)" ] || return 0
    sleep 0.5
  done
  fail 'the app is still open. Quit it, then run this again.'
}

uninstall() {
  quit_app
  # a copy installed elsewhere (a .deb, or one dragged to /Applications) uses the same data
  if [ "${1:-}" = --delete-data ] && pgrep -x kikitori >/dev/null; then
    fail 'another copy of the app is open. Quit it, then run this again. Nothing was removed.'
  fi
  rm -rf "$app"
  [ $system = mac ] || rm -f "$entry"
  if [ "${1:-}" = --delete-data ]; then
    rm -rf "$data"
    echo "$more" | while IFS= read -r dir; do rm -rf "$dir"; done
    echo 'Kikitori, its settings and its language packs are removed.'
  else
    echo "Kikitori is removed. Your settings and language packs are kept; --delete-data removes them."
  fi
  [ ! -e "$other" ] || echo "Another copy is still installed in $other."
}

# the file to download, by system and processor
wanted() {
  # a terminal running under Rosetta calls Apple silicon x86_64
  [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ] && machine=arm64 || machine=$(uname -m)
  case "$system $machine" in
    'mac arm64') echo '_aarch64\.dmg' ;;
    'mac x86_64') echo '_x64\.dmg' ;;
    'linux x86_64') echo '_amd64\.AppImage' ;;
    *) fail "there is no app for $system on $machine." ;;
  esac
}

unpack_mac() {
  hdiutil attach -quiet -nobrowse -readonly -mountpoint "$temp/disk" "$temp/$file"
  ditto "$temp/disk/Kikitori.app" "$app.new"
  hdiutil detach -quiet "$temp/disk"
}

# unpacked rather than kept as an AppImage, so it needs no FUSE
unpack_linux() {
  chmod +x "$temp/$file"
  (cd "$temp" && "./$file" --appimage-extract >/dev/null)
  mv "$temp/squashfs-root" "$app.new"
}

menu_entry() {
  mkdir -p "$(dirname "$entry")"
  cat > "$entry" <<END
[Desktop Entry]
Type=Application
Name=Kikitori
Comment=Live captions for language learners
Exec="$app/AppRun"
Icon=$app/.DirIcon
Categories=Education;
END
}

install() {
  name=$(wanted)
  mkdir -p "$(dirname "$app")"
  # beside the app: /tmp may not allow programs to run
  temp=$(mktemp -d "$(dirname "$app")/.kikitori.XXXXXX")
  trap 'rm -rf "$temp" "$app.new"' EXIT
  curl -fsSL "$url/SHA256SUMS" -o "$temp/SHA256SUMS" || fail "no release found at $url"
  sum=$(grep -E "^[0-9a-f]{64}  Kikitori_[0-9A-Za-z.-]+$name\$" "$temp/SHA256SUMS" | head -n 1)
  file=${sum#*  }
  [ -n "$file" ] || fail 'that release has no app for this computer.'
  echo "Downloading $file"
  curl -fL --progress-bar "$url/$file" -o "$temp/$file"
  command -v sha256sum >/dev/null && check=sha256sum || check='shasum -a 256'
  (cd "$temp" && echo "$sum" | $check -c - >/dev/null 2>&1) || fail 'the download does not match its checksum. Nothing was installed.'
  rm -rf "$app.new"
  unpack_$system
  quit_app
  rm -rf "$app"
  mv "$app.new" "$app"
  if [ $system = mac ]; then
    # Launch Services takes a moment to forget a copy that has just quit
    open "$app" 2>/dev/null || { sleep 1; open "$app"; }
  else
    menu_entry
    [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] || nohup "$app/AppRun" >/dev/null 2>&1 &
  fi
  echo "Kikitori is in $(dirname "$app") and is opening. Run this again to update it."
}

main() {
  case "${1:-}" in
    '') install ;;
    --uninstall) uninstall "${2:-}" ;;
    *) fail "unknown option $1" ;;
  esac
}

# last, so a download cut short runs nothing
main "$@"
