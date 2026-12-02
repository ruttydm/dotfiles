#!/usr/bin/env bash
# New-machine setup. From a clone of this repo:
#   ./install.sh
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$root"

os="$(uname -s)"

need_cmd() {
  command -v "$1" >/dev/null 2>&1
}

stow_packages() {
  local pkg status=0
  for pkg in "$@"; do
    echo "Linking $pkg"
    if stow --restow --target="$HOME" "$pkg"; then
      continue
    fi
    echo "Could not link $pkg: an existing file is in the way. Move or merge it, then re-run." >&2
    status=1
  done
  return "$status"
}

install_linux_packages() {
  local pkgs=(stow pipewire-zeroconf ghostty cmake ninja gcc pkgconf patch python binutils rclone) missing=() pkg
  for pkg in "${pkgs[@]}"; do
    if ! pacman -Q "$pkg" >/dev/null 2>&1; then
      missing+=("$pkg")
    fi
  done
  if ((${#missing[@]} == 0)); then
    echo "Arch packages already installed: ${pkgs[*]}"
    return
  fi
  echo "Installing Arch packages: ${missing[*]}"
  if need_cmd omarchy; then
    omarchy pkg add "${missing[@]}"
  else
    sudo pacman -S --needed --noconfirm "${missing[@]}"
  fi
}

# Starts a cloud mount only after its remote exists. rclone.conf holds tokens
# and the Apple ID password, so it stays on the machine and out of this repo.
enable_rclone_mounts() {
  need_cmd rclone || return 0
  need_cmd systemctl || return 0
  local name folder label remotes bookmark file
  remotes="$(rclone listremotes 2>/dev/null || true)"
  systemctl --user daemon-reload
  file="${XDG_CONFIG_HOME:-$HOME/.config}/gtk-3.0/bookmarks"
  mkdir -p "$(dirname "$file")"
  [[ -f "$file" ]] || : >"$file"
  while IFS='|' read -r name folder label; do
    [[ -n "$name" ]] || continue
    grep -qx "${name}:" <<<"$remotes" || continue
    echo "Enabling rclone mount $name"
    systemctl --user enable --now "rclone-${name}.service"
    bookmark="file://${HOME}/Cloud/${folder} ${label}"
    grep -qxF "$bookmark" "$file" || printf '%s\n' "$bookmark" >>"$file"
  done <<'EOF'
gdrive-personal|gdrive-personal|Google Drive
gdrive-ginger|gdrive-ginger|Ginger Drive
onedrive-personal|onedrive-personal|OneDrive
icloud|icloud|iCloud
EOF
}

# Omarchy Control and the iCloud apps. Sign-in stays manual. iCloud Drive's
# own sync is not started: files use the rclone mounts above.
install_pinned_script() {
  local url="$1" sha="$2"
  shift 2
  local tmp
  tmp="$(mktemp)"
  curl -fsSL -o "$tmp" "$url"
  echo "$sha  $tmp" | sha256sum -c
  sudo bash "$tmp" "$@"
  rm -f "$tmp"
}

install_omarchy_control() {
  if pacman -Q omarchy-control >/dev/null 2>&1; then
    return 0
  fi
  echo "Installing Omarchy Control"
  install_pinned_script \
    https://raw.githubusercontent.com/last-refuge/omarchy-control/main/install.sh \
    503e9a676e886b24069b5cc814c75e1c1c7b45e424938607496b1ce4bf4a91e0 \
    --yes
  if need_cmd omarchy-control; then
    omarchy-control integrate menu || true
  fi
}

install_icloud_apps() {
  if ! pacman -Q icloud-notes >/dev/null 2>&1; then
    echo "Installing iCloud Notes, Photos, Find My, and Reminders"
    install_pinned_script \
      https://github.com/ferdousbhai/icloud-for-omarchy/releases/download/v0.15.1/install.sh \
      f29c8437689072603c92cce18e13ec3b89a878d24f02307e8406287b3de7bbb8
  fi
  if need_cmd systemctl; then
    systemctl --user enable --now icloud-notes-background.timer icloud-reminders-background.timer 2>/dev/null || true
  fi
}

# Third-party Omarchy plugins are git clones under ~/.config/omarchy/plugins,
# same as extra themes. Do not Stow them.
ensure_omarchy_git_plugin() {
  local id="$1" url="$2"
  if [[ ! -d "$HOME/.config/omarchy/plugins/$id" ]]; then
    echo "Installing Omarchy plugin $id"
    omarchy plugin add "$url" --enable --yes
  fi
}

ensure_which_key_integration() {
  local dir="$HOME/.config/omarchy/plugins/huacnlee.which-key"
  local status
  [[ -x "$dir/scripts/integration-status" && -x "$dir/scripts/enable-integration" ]] || return 0
  status="$("$dir/scripts/integration-status" || true)"
  if [[ "$status" != "enabled" ]]; then
    echo "Enabling which-key Super-hold integration"
    "$dir/scripts/enable-integration"
  fi
}

install_omarchy_extra_plugins() {
  ensure_omarchy_git_plugin huacnlee.which-key https://github.com/huacnlee/omarchy-which-key.git
  ensure_which_key_integration
  ensure_omarchy_git_plugin omamail https://github.com/huacnlee/omamail.git
  local omamail_backend="$HOME/.config/omarchy/plugins/omamail/scripts/backend-runtime.py"
  if [[ -f "$omamail_backend" ]] && ! python3 "$omamail_backend" status | grep -q '"state": "ready"'; then
    echo "Installing Omamail backend"
    python3 "$omamail_backend" install
  fi
  # shell.json owns bar order. plugin enable --after would rearrange it.
  # The quote ticker is the RFinance pill (ginger-hq apps/rfinance), which replaced the
  # io.github.5d0tal1gat0r.stocks widget; install_ginger runs its installer.
  # Service plugin: Grok and Cursor tabs in the stock Agents panel. shell.json
  # lists it, so do not --enable here (that rewrites the whole bar config).
  if [[ ! -d "$HOME/.config/omarchy/plugins/omarchy-spacexai-usage" ]]; then
    echo "Installing Grok and Cursor usage collector"
    omarchy plugin add https://github.com/jexmarc/omarchy-spacexai-usage.git --yes
  fi
  ensure_glm_usage_collector
}

# Writes zai.json only. The stock updater never sees collectors outside
# /usr/share/omarchy/bin, and the full Agent Usage Plus runner would also
# overwrite the Cursor record owned by omarchy-spacexai-usage.
ensure_glm_usage_collector() {
  local src="${XDG_CACHE_HOME:-$HOME/.cache}/dotfiles/agent-usage-plus"
  local bin="$HOME/.local/share/agent-usage-plus-collectors/bin/agent-usage-plus-collectors"
  if [[ ! -x "$bin" ]]; then
    echo "Installing GLM Coding Plan usage collector"
    mkdir -p "$(dirname "$src")"
    if [[ ! -d "$src/.git" ]]; then
      git clone --depth 1 https://github.com/viganogabriele/agent-usage-plus.git "$src"
    fi
    "$src/collectors/install.sh"
  fi
  if [[ -x "$HOME/.local/bin/omarchy-zai-usage-auth" ]]; then
    "$HOME/.local/bin/omarchy-zai-usage-auth" || true
  fi
  if [[ -f "$HOME/.config/systemd/user/omarchy-zai-usage.timer" ]]; then
    systemctl --user daemon-reload
    systemctl --user enable --now omarchy-zai-usage.timer
  fi
  if [[ -f "$HOME/.config/systemd/user/omarchy-agent-usage-names.path" ]]; then
    systemctl --user enable --now omarchy-agent-usage-names.path
    "$HOME/.local/bin/omarchy-agent-usage-names" || true
  fi
  if [[ -x "$bin" ]]; then
    "$bin" update zai || echo "GLM quota refresh failed; the timer will retry." >&2
  fi
}

# Omarchy copies HEY and Basecamp back into the launcher on update.
# The same hook points Super+Shift+E and Super+Shift+C at Omamail.
remove_hey_basecamp() {
  local script="$root/omarchy/.config/omarchy/hooks/post-update.d/remove-hey-basecamp"
  local link="$HOME/.config/omarchy/hooks/post-update.d/remove-hey-basecamp"
  [[ -f $script ]] || return 0
  chmod +x "$script"
  if [[ ! -e $link ]]; then
    mkdir -p "$(dirname "$link")"
    ln -s "../../../../Projects/dotfiles/omarchy/.config/omarchy/hooks/post-update.d/remove-hey-basecamp" "$link"
  fi
  echo "Removing HEY and Basecamp"
  "$script"
}

ensure_bash_aliases() {
  local line='[[ -r "$HOME/.bash_aliases" ]] && source "$HOME/.bash_aliases"'
  if ! grep -Fqx "$line" "$HOME/.bashrc" 2>/dev/null; then
    printf '\n# User aliases managed by dotfiles\n%s\n' "$line" >> "$HOME/.bashrc"
  fi
}

# The clock follows the system zone. This dispatcher re-points that zone when
# a physical network comes up, so travel does not leave the bar on the last city.
install_timezone_autoupdate() {
  local bin="$HOME/.local/bin/omarchy-timezone-auto"
  local dest=/etc/NetworkManager/dispatcher.d/99-omarchy-timezone
  local tmp
  [[ -x "$bin" ]] || return 0
  tmp="$(mktemp)"
  {
    echo '#!/bin/bash'
    printf 'export OMARCHY_TZ_USER=%q\n' "$USER"
    printf 'exec %q "$@"\n' "$bin"
  } >"$tmp"
  if [[ -f "$dest" ]] && cmp -s "$tmp" "$dest"; then
    rm -f "$tmp"
    return 0
  fi
  echo "Installing NetworkManager timezone dispatcher"
  if sudo install -m 755 "$tmp" "$dest"; then
    rm -f "$tmp"
  else
    rm -f "$tmp"
    echo "Could not install $dest. Re-run ./install.sh once sudo is available." >&2
  fi
}

# Ginger dev boxes from this laptop: shared SSH connections and mosh to rz and pi,
# Super+Alt+R/P/T/D/M, the Ginger menu, RFinance and ntfy pushes on the desktop. README: Ginger dev boxes.
install_ginger() {
  stow_packages ginger || stow_status=$?
  if ! pacman -Q mosh >/dev/null 2>&1; then
    echo "Installing mosh (rz uses it when the box has mosh-server too)"
    if need_cmd omarchy; then
      omarchy pkg add mosh || echo "Could not install mosh; rz falls back to ssh." >&2
    else
      sudo pacman -S --needed --noconfirm mosh || echo "Could not install mosh; rz falls back to ssh." >&2
    fi
  fi
  # bindings.lua belongs to Omarchy and Which Key, so only a require line goes in.
  local bindings="$HOME/.config/hypr/bindings.lua" line='require("hypr.ginger")'
  if [[ -f "$bindings" ]] && ! grep -Fqx "$line" "$bindings"; then
    echo "Adding the Ginger keybindings to $bindings"
    printf '\n-- Ginger dev boxes: Super+Alt+R/P/T/D/M (dotfiles ginger package)\n%s\n' "$line" >>"$bindings"
  fi
  # RFinance, the portfolio bar pill and overlay, lives in the private ginger-hq repo; its
  # installer links the plugin files and writes the first data file.
  local rfinance="$HOME/Projects/ginger-hq/apps/rfinance/bin/install"
  if [[ -x "$rfinance" ]]; then
    "$rfinance" || echo "RFinance install failed; run $rfinance by hand." >&2
  fi
  # Tailscale SSH runs remote commands with PATH=/usr/local/bin:/usr/bin:/bin and no
  # shell setup, so `ssh tp dev ...` from another box would not find dev otherwise.
  if [[ -x "$HOME/.local/bin/dev" && ! -e /usr/local/bin/dev ]]; then
    echo "Linking dev into /usr/local/bin for non-interactive SSH"
    sudo ln -s "$HOME/.local/bin/dev" /usr/local/bin/dev || echo "Could not link /usr/local/bin/dev (needs sudo)." >&2
  fi
  if [[ "$(git config --global init.defaultBranch || true)" != main ]]; then
    git config --global init.defaultBranch main
  fi
  if [[ -f "$HOME/.config/systemd/user/ginger-ntfy-desktop.service" ]]; then
    echo "Enabling desktop notifications for high-priority ntfy pushes"
    systemctl --user daemon-reload
    systemctl --user enable --now ginger-ntfy-desktop.service
  fi
}

stow_status=0

case "$os" in
  Darwin)
    echo "Setting up macOS packages: ghostty herdr"
    if ! need_cmd stow; then
      if ! need_cmd brew; then
        echo "Homebrew is required to install stow. Install it from https://brew.sh then re-run." >&2
        exit 1
      fi
      brew install stow
    fi
    stow_packages ghostty herdr || stow_status=$?
    ;;
  Linux)
    if ! need_cmd pacman; then
      echo "This install script only knows Arch/Omarchy on Linux (needs pacman)." >&2
      exit 1
    fi
    echo "Setting up Linux packages: bash hypr pipewire ghostty-linux wallpaper tailscale logiops cua omarchy rclone"
    install_linux_packages
    stow_packages bash hypr pipewire ghostty-linux wallpaper tailscale logiops cua omarchy rclone || stow_status=$?
    remove_hey_basecamp
    enable_rclone_mounts
    install_omarchy_control
    install_icloud_apps
    install_timezone_autoupdate
    ensure_bash_aliases
    if [[ -x "$HOME/.local/bin/cua-setup" ]]; then
      cua-setup
      cua-build-hyprland || echo "Cua observation is installed; plugin build needs a matching native profile. See cua/README.md." >&2
    fi
    if need_cmd omarchy; then
      omarchy pkg aur add logiops || true
    fi
    if need_cmd logid && [[ -f "$HOME/.config/logid.cfg" ]]; then
      echo "Installing MX Master 3S logid config and enabling logid"
      sudo cp "$HOME/.config/logid.cfg" /etc/logid.cfg
      sudo systemctl enable --now logid.service || true
    fi
    echo "Restarting PipeWire so AirPlay speakers (HomePods) show up as outputs"
    systemctl --user restart wireplumber pipewire pipewire-pulse
    if [[ -f "$HOME/.config/systemd/user/omarchy-wallpaper-orbit.timer" ]]; then
      echo "Enabling the Omarchy wallpaper orbit timer"
      systemctl --user daemon-reload
      systemctl --user enable --now omarchy-wallpaper-orbit.timer
    fi
    if [[ -f "$HOME/.config/systemd/user/omarchy-appearance-auto.timer" ]]; then
      echo "Enabling sunrise and sunset theme switching"
      systemctl --user daemon-reload
      systemctl --user enable --now omarchy-appearance-auto.timer
    fi
    if need_cmd tailscale && tailscale status >/dev/null 2>&1; then
      echo "Enabling Tailscale SSH so other tailnet devices can log in"
      if ! enable-tailscale-ssh; then
        echo "Could not finish Tailscale SSH (needs sudo for the firewall and tailscaled restart). Re-run: enable-tailscale-ssh" >&2
      fi
    fi
    install_ginger
    if need_cmd omarchy; then
      omarchy default terminal ghostty
      echo "Installing Zen Browser and making it the default"
      omarchy install browser zen
      omarchy default browser zen
      if [[ ! -d "$HOME/.config/omarchy/themes/netrunner" ]]; then
        echo "Installing Pierre-Aoki Netrunner theme"
        omarchy theme install https://github.com/Pierre-Aoki/omarchy-netrunner-theme
      fi
      echo "Installing extra Omarchy plugins"
      install_omarchy_extra_plugins
    fi
    ;;
  *)
    echo "Unsupported OS: $os" >&2
    exit 1
    ;;
esac

if ((stow_status == 0)); then
  echo "Done. Configs in $root are now linked into $HOME."
else
  echo "Finished with some packages unlinked. Re-run after resolving the conflicts above." >&2
fi
if [[ "$os" == Linux ]]; then
  echo "To play through the Office HomePods, pick 'Office' in the volume mixer (the stereo-pair leader, not 'Office (2)')."
fi
exit "$stow_status"
