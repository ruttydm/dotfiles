#!/bin/bash
# Installs Gingerscape for this user: the app, its launcher entry and the feed.
#
#   scripts/install.sh                  build it here
#   scripts/install.sh --binary FILE    use one that was built on another machine
#   scripts/install.sh --remove         take it off again (keeps your list of boxes)
set -euo pipefail
cd "$(dirname "$0")/.."
id=biz.gingermedia.gingerscape
bin=$HOME/.local/bin/gingerscape
data=${XDG_DATA_HOME:-$HOME/.local/share}
config=${XDG_CONFIG_HOME:-$HOME/.config}
entry=$data/applications/$id.desktop
icon=$data/icons/hicolor/scalable/apps/$id.svg
unit=$config/systemd/user/gingerscape.service
boxes=$config/gingerscape/boxes

case "${1:-}" in
  --remove)
    systemctl --user disable --now gingerscape.service 2>/dev/null || true
    rm -f "$bin" "$entry" "$icon" "$unit"
    systemctl --user daemon-reload
    exit
    ;;
  --binary)
    built=${2:?"Name the file: --binary FILE"}
    ;;
  "")
    if ! command -v cargo >/dev/null; then
      echo "Gingerscape is built with Rust. Install it with: omarchy install dev-env rust" >&2
      echo "Or build it on another machine and pass the file with --binary." >&2
      exit 1
    fi
    cargo build --release --locked
    built=${CARGO_TARGET_DIR:-target}/release/gingerscape
    ;;
  *)
    sed -n '2,6s/^# \{0,1\}//p' "$0" >&2
    exit 2
    ;;
esac

"$built" --help >/dev/null # Stop here when it cannot run on this machine.
install -Dm755 "$built" "$bin"
install -Dm644 assets/icon.svg "$icon"
install -Dm644 assets/gingerscape.service "$unit"
mkdir -p "$(dirname "$entry")"
cat > "$entry" <<ENTRY
[Desktop Entry]
Type=Application
Name=Gingerscape
Comment=Every T3 Code session, at work on a map
Exec="$bin"
Icon=$id
Terminal=false
Categories=Development;Monitor;
Keywords=T3;agents;sessions;map;
StartupWMClass=$id
ENTRY
update-desktop-database "$data/applications" 2>/dev/null || true

if [ ! -e "$boxes" ]; then
  mkdir -p "$(dirname "$boxes")"
  cat > "$boxes" <<'BOXES'
# The other machines that run T3 Code, one SSH host per line. This one is always included.
# After a change: systemctl --user restart gingerscape
BOXES
fi
systemctl --user daemon-reload
systemctl --user enable gingerscape.service
systemctl --user restart gingerscape.service
echo "Gingerscape is in the launcher. It watches this machine and the boxes in $boxes"
