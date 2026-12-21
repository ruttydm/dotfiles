#!/usr/bin/env bash
# New-machine setup. From a clone of this repo:
#   ./install.sh
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$root"

os="$(uname -s)"
arch="$(uname -m)"

# Which laptop this is. ThinkPad-only packages (dock monitor layout, Intel SOF
# audio, logiops, Cua) are linked only on "thinkpad". Override with
# DOTFILES_PROFILE=thinkpad|apple|generic ./install.sh
detect_profile() {
  local model=""
  if [[ -r /proc/device-tree/model ]]; then
    model="$(tr -d '\0' </proc/device-tree/model)"
  elif [[ -r /sys/class/dmi/id/product_version ]]; then
    model="$(cat /sys/class/dmi/id/product_version /sys/class/dmi/id/product_family 2>/dev/null || true)"
  fi
  case "$model" in
    *Apple*) echo apple ;;
    *ThinkPad*) echo thinkpad ;;
    *) echo generic ;;
  esac
}
profile="${DOTFILES_PROFILE:-}"
if [[ "$os" == Linux && -z "$profile" ]]; then
  profile="$(detect_profile)"
fi

need_cmd() {
  command -v "$1" >/dev/null 2>&1
}

# A fresh Omarchy install writes its own copy of some files this repo manages
# (hypr/input.lua, ghostty/config, ...). A copy that is still byte-for-byte
# Omarchy's template holds nothing of yours, so it is moved aside as
# <file>.omarchy-default and the link can go in. A file you changed is left
# alone and Stow stops on it, as before.
move_aside_omarchy_templates() {
  local pkg="$1" src rel dest template
  local templates="${OMARCHY_PATH:-/usr/share/omarchy}/config"
  [[ -d "$templates" ]] || return 0
  while IFS= read -r -d '' src; do
    rel="${src#"$root/$pkg/"}"
    [[ "$rel" == .config/* ]] || continue
    dest="$HOME/$rel"
    template="$templates/${rel#.config/}"
    if [[ -f "$dest" && ! -L "$dest" && -f "$template" ]] && cmp -s "$dest" "$template"; then
      echo "Moving Omarchy's untouched $dest aside to ${dest}.omarchy-default"
      mv "$dest" "${dest}.omarchy-default"
    fi
  done < <(find "$root/$pkg" -type f -print0)
}

stow_packages() {
  local pkg status=0
  for pkg in "$@"; do
    echo "Linking $pkg"
    [[ "$os" == Linux ]] && move_aside_omarchy_templates "$pkg"
    if stow --restow --target="$HOME" "$pkg"; then
      continue
    fi
    echo "Could not link $pkg: an existing file is in the way. Move or merge it, then re-run." >&2
    status=1
  done
  return "$status"
}

install_linux_packages() {
  # The compiler toolchain that used to be here built the Cua Hyprland plugin;
  # that is an Omarchy package now (cua/README.md).
  # npm: the Thunderbird AI Bridge CLI. python-yaml: RFinance (ginger-hq).
  local pkgs=(stow pipewire-zeroconf ghostty jq python python-yaml npm rclone) missing=() pkg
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
  if [[ "$arch" != x86_64 ]]; then
    echo "Skipping Omarchy Control: upstream only builds it for x86_64, this is $arch."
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
  if ! pacman -Q thunderbird >/dev/null 2>&1; then
    echo "Installing Thunderbird"
    omarchy pkg add thunderbird
  fi
  if [[ -f /usr/share/applications/org.mozilla.Thunderbird.desktop ]]; then
    xdg-mime default org.mozilla.Thunderbird.desktop x-scheme-handler/mailto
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
  ensure_omarchy_overview
  ensure_glm_usage_collector
  ensure_agy_usage_keyring
}

# Mission Control overlay. This Omarchy refuses the published manifest because
# kind "menu" has no entryPoints.menu. The shell loads the overlay entry, and
# the menu kind is only what grants the app list, so point menu at that file.
# shell.json enables the plugin. Do not pass --enable: that rewrites the bar.
# The manifest edit is local, so `omarchy plugin update omarchy-overview`
# cannot fast-forward until upstream adds the entry point. Run this again
# after a reset; it puts the line back.
ensure_omarchy_overview() {
  local dir="$HOME/.config/omarchy/plugins/omarchy-overview"
  local url="https://github.com/AyushKr2003/omarchy-overview.git"
  local manifest="$dir/manifest.json"
  if [[ ! -d "$dir/.git" ]]; then
    echo "Installing workspace overview"
    rm -rf "$dir"
    git clone -- "$url" "$dir"
  fi
  if [[ -f "$manifest" ]] && ! jq -e '.entryPoints.menu' "$manifest" >/dev/null; then
    jq '.entryPoints.menu = .entryPoints.overlay' "$manifest" >"$manifest.tmp"
    mv "$manifest.tmp" "$manifest"
  fi
  omarchy-plugin-validate "$dir"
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

# agy 1.5 keeps its sign-in under keyring username "antigravity-unified", but
# Omarchy 4.6's usage collector (omarchy-agent-usage-agy) only looks up
# "antigravity", so the Agents panel shows no Antigravity usage. Store a copy
# under the old name. The collector then asks `agy -p /usage`, which uses agy's
# own, refreshed sign-in; the copy only says that one exists. Drop this once
# Omarchy reads the new name.
ensure_agy_usage_keyring() {
  need_cmd secret-tool || return 0
  secret-tool lookup service gemini username antigravity >/dev/null 2>&1 && return 0
  secret-tool lookup service gemini username antigravity-unified >/dev/null 2>&1 || return 0
  echo "Pointing Omarchy's Antigravity usage at agy's sign-in"
  secret-tool lookup service gemini username antigravity-unified |
    secret-tool store --label="Password for 'antigravity' on 'gemini' (copy of antigravity-unified for omarchy usage)" \
      service gemini username antigravity
}

# tb and tb-bridge talk to the Thunderbird add-on on localhost. The token stays
# in ~/.config/thunderbird-cli (mode 0700, files 0600) and is never printed.
# Direct send stays off; that switch is inside the add-on, not here.
install_thunderbird_bridge() {
  if ! need_cmd npm; then
    local candidate
    for candidate in \
      "$HOME/.local/share/mise/shims/npm" \
      "$HOME/.local/share/mise/installs/node/latest/bin/npm"
    do
      if [[ -x "$candidate" ]]; then
        PATH="$(dirname "$candidate"):$PATH"
        break
      fi
    done
  fi
  if ! need_cmd npm; then
    echo "npm is not installed, so the Thunderbird AI Bridge was not installed." >&2
    return 0
  fi
  local json
  json="$(npm ls -g --prefix "$HOME/.local" --depth=0 --json 2>/dev/null || true)"
  if ! python3 -c 'import json,sys
try:
    deps=(json.loads(sys.argv[1] or "{}")).get("dependencies") or {}
except Exception:
    sys.exit(1)
sys.exit(0 if deps.get("thunderbird-cli",{}).get("version")=="1.2.0" and deps.get("thunderbird-cli-bridge",{}).get("version")=="1.2.0" else 1)' "$json"; then
    echo "Installing thunderbird-cli and thunderbird-cli-bridge 1.2.0"
    npm install -g --prefix "$HOME/.local" thunderbird-cli@1.2.0 thunderbird-cli-bridge@1.2.0
  fi

  python3 - <<'PY'
import json, os, secrets
from pathlib import Path
cfg = Path.home() / ".config" / "thunderbird-cli"
cfg.mkdir(mode=0o700, exist_ok=True)
os.chmod(cfg, 0o700)
env_path = cfg / "bridge.env"
conf_path = cfg / "config.json"

def read_token(path):
    if not path.is_file():
        return None
    for line in path.read_text().splitlines():
        if line.startswith("TB_AUTH_TOKEN="):
            token = line.split("=", 1)[1].strip()
            return token or None
    return None

def read_config_token(path):
    if not path.is_file():
        return None
    try:
        data = json.loads(path.read_text())
    except json.JSONDecodeError:
        return None
    token = (data.get("bridge") or {}).get("authToken")
    return token if isinstance(token, str) and token else None

token = read_token(env_path) or read_config_token(conf_path) or secrets.token_hex(32)
if not env_path.is_file():
    fd = os.open(env_path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(fd, "w") as fh:
        fh.write(f"TB_AUTH_TOKEN={token}\n")
else:
    os.chmod(env_path, 0o600)
if not conf_path.is_file():
    payload = {
        "bridge": {"host": "127.0.0.1", "httpPort": 7700, "authToken": token},
        "defaults": {"limit": 25, "fields": None, "compact": False, "maxBody": None},
    }
    fd = os.open(conf_path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(fd, "w") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")
else:
    os.chmod(conf_path, 0o600)
print("Thunderbird bridge config is in place")
PY

  local cache xpi url sha running profile_state
  cache="${XDG_CACHE_HOME:-$HOME/.cache}/dotfiles"
  xpi="$cache/thunderbird_ai_bridge-2.2.0-tb.xpi"
  url="https://github.com/vitalio-sh/thunderbird-cli/releases/download/v1.2.0/thunderbird_ai_bridge-2.2.0-tb.xpi"
  sha="5aaef054b11f370e5a677b452aded8566509e9d35afc97667aa3fde35bc11631"
  mkdir -p "$cache"
  if [[ ! -f "$xpi" ]] || ! echo "$sha  $xpi" | sha256sum -c --status; then
    echo "Downloading Thunderbird AI Bridge add-on"
    curl -fsSL -o "$xpi.partial" "$url"
    mv "$xpi.partial" "$xpi"
    echo "$sha  $xpi" | sha256sum -c
  fi
  if pgrep -x thunderbird >/dev/null 2>&1; then
    running=running
  else
    running=stopped
  fi
  profile_state="$(python3 - "$xpi" "$sha" "$running" <<'PY'
import configparser, hashlib, json, os, shutil, sys

xpi_src, expected, running = sys.argv[1:]
addon_id = "thunderbird-ai@extension"
home = os.path.expanduser("~")

def profile():
    for ini in (
        os.path.join(home, ".config/thunderbird/profiles.ini"),
        os.path.join(home, ".thunderbird/profiles.ini"),
    ):
        if not os.path.isfile(ini):
            continue
        cp = configparser.ConfigParser()
        cp.read(ini)
        base = os.path.dirname(ini)
        installs = [s for s in cp.sections() if s.startswith("Install") and cp.has_option(s, "Default")]
        installs.sort(key=lambda s: cp.get(s, "Locked", fallback="0") != "1")
        if installs:
            return os.path.join(base, cp.get(installs[0], "Default"))
        for s in cp.sections():
            if s.startswith("Profile") and cp.get(s, "Name", fallback="") == "default-release":
                path = cp.get(s, "Path")
                if cp.get(s, "IsRelative", fallback="1") == "1":
                    return os.path.join(base, path)
                return path
    return None

def digest(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()

prof = profile()
if not prof or not os.path.isdir(prof):
    print("no-profile")
    raise SystemExit
dest = os.path.join(prof, "extensions", addon_id + ".xpi")
if os.path.isfile(dest) and digest(dest) == expected:
    print("present")
    raise SystemExit
if running == "running":
    print("busy")
    raise SystemExit
os.makedirs(os.path.dirname(dest), mode=0o700, exist_ok=True)
shutil.copyfile(xpi_src, dest)
os.chmod(dest, 0o644)
cache = os.path.join(prof, "addonStartup.json.lz4")
if os.path.isfile(cache):
    os.remove(cache)
# Profile sideloads stay disabled while autoDisableScopes includes the profile
# bit. Drop that until Thunderbird has enabled this one add-on.
ext = os.path.join(prof, "extensions.json")
active = False
if os.path.isfile(ext):
    try:
        data = json.load(open(ext))
    except json.JSONDecodeError:
        data = {}
    for addon in data.get("addons", []):
        if addon.get("id") == addon_id and addon.get("active") and not addon.get("userDisabled"):
            active = True
if not active:
    user_js = os.path.join(prof, "user.js")
    marker = "// Let the Thunderbird AI Bridge sideload enable on first launch.\n"
    pref = 'user_pref("extensions.autoDisableScopes", 0);\n'
    text = open(user_js).read() if os.path.isfile(user_js) else ""
    if marker not in text:
        with open(user_js, "a") as fh:
            if text and not text.endswith("\n"):
                fh.write("\n")
            fh.write(marker)
            fh.write(pref)
print("installed")
PY
)"
  case "$profile_state" in
    present) ;;
    installed)
      echo "Thunderbird AI Bridge add-on is in the profile. Open Thunderbird to load it."
      ;;
    busy)
      echo "Thunderbird is running, so the add-on file was left as it is. Quit Thunderbird and re-run ./install.sh to update it." >&2
      ;;
    no-profile)
      echo "Thunderbird has no profile yet. Open it once, then re-run ./install.sh to install the AI Bridge add-on."
      ;;
  esac

  if [[ -f "$HOME/.config/systemd/user/tb-bridge.service" ]]; then
    systemctl --user daemon-reload
    systemctl --user enable --now tb-bridge.service
  fi
}

# The unit ships in the thunderbird package. A copy made before that package
# existed blocks Stow; an identical copy can be replaced by the link.
prepare_thunderbird_stow() {
  local src="$root/thunderbird/.config/systemd/user/tb-bridge.service"
  local dest="$HOME/.config/systemd/user/tb-bridge.service"
  [[ -f "$src" && -f "$dest" && ! -L "$dest" ]] || return 0
  if cmp -s "$src" "$dest"; then
    rm "$dest"
  fi
}

# Omarchy copies HEY and Basecamp back into the launcher on update.
# The same hook points Super+Shift+E and Super+Shift+C at Thunderbird.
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

# Vivaldi on the MacBook. Arch's own recipe builds it for aarch64 from Vivaldi's
# official build, pinned by sha512, but Arch Linux ARM does not ship the package,
# so build it here. A re-run rebuilds only when Arch's recipe has a newer version.
# GenOffice: an open-source office suite with a CLI and MCP server that agents use to edit real
# .docx/.xlsx/.pptx files. genoffice-bin repackages the official release deb, which is x86_64
# only for now. Upstream merged arm64 Linux packaging (genoffice#2474) but has not shipped it, so
# on aarch64 build it from source until it does (README: GenOffice).
install_genoffice() {
  if [[ "$arch" == x86_64 ]]; then
    if ! pacman -Q genoffice-bin >/dev/null 2>&1; then
      echo "Installing GenOffice from the AUR (genoffice-bin)"
      yay -S --needed --noconfirm genoffice-bin
    fi
  elif [[ ! -x "$HOME/.local/opt/GenOffice/genoffice" ]]; then
    echo "Skipping GenOffice: no official $arch build yet. README: GenOffice has the source build."
    return 0
  fi
  ensure_genoffice_glm
}

# GLM in GenOffice through the Z.ai coding-plan endpoint, the one omp uses (the general
# api.z.ai/api/paas endpoint has no balance on this key). The settings name the ZAI_API_KEY
# variable instead of holding the key; genoffice-app loads it from the ginger creds bundle.
# Written only when GenOffice has no AI settings yet, so choices made in the app stay.
ensure_genoffice_glm() {
  local f="$HOME/.config/GenOffice/ai-settings.json"
  [[ -f "$f" || ! -r "$HOME/.config/ginger/creds/zai.env" ]] && return 0
  mkdir -p "$(dirname "$f")"
  (umask 077; cat >"$f" <<'JSON'
{
  "provider": "custom",
  "providers": {
    "custom": {
      "apiKey": "",
      "model": "glm-5.4",
      "baseUrl": "https://api.z.ai/api/coding/paas/v4",
      "profile": { "api": "openai-compatible", "apiKeyEnv": "ZAI_API_KEY" }
    }
  },
  "customEndpoint": "zai-coding",
  "customEndpoints": [
    {
      "id": "zai-coding",
      "name": "Z.ai GLM (coding plan)",
      "baseUrl": "https://api.z.ai/api/coding/paas/v4",
      "apiKey": "",
      "model": "glm-5.4",
      "models": ["glm-5.4", "glm-5.3", "glm-5.3-flash"],
      "api": "openai-compatible",
      "apiKeyEnv": "ZAI_API_KEY"
    }
  ]
}
JSON
  )
  echo "GenOffice uses GLM 5.4 through Z.ai"
}

install_vivaldi() {
  local src="${XDG_CACHE_HOME:-$HOME/.cache}/dotfiles/vivaldi-pkgbuild" want have
  if [[ -d "$src/.git" ]]; then
    git -C "$src" pull -q --ff-only || true
  else
    mkdir -p "$(dirname "$src")"
    git clone -q https://gitlab.archlinux.org/archlinux/packaging/packages/vivaldi.git "$src"
  fi
  want="$(source "$src/PKGBUILD" >/dev/null 2>&1; echo "$pkgver-$pkgrel")"
  have="$(pacman -Q vivaldi 2>/dev/null | awk '{print $2}' || true)"
  if [[ "$have" != "$want" ]]; then
    echo "Building Vivaldi $want from Arch's recipe"
    (cd "$src" && makepkg -si --needed --noconfirm)
  fi
  # omarchy default browser only knows its own list; set the handler the way it
  # does, through mimeapps.list. omarchy-launch-browser follows that file.
  env -u BROWSER XDG_CURRENT_DESKTOP= xdg-settings set default-web-browser vivaldi-stable.desktop
  echo "Vivaldi is the default browser"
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
  # ~/.ssh/config pins rz and pi by IP with ginger-dev's known_hosts, written from
  # boxes.toml. A laptop that is not a dev box still needs that file, so clone
  # ginger-dev (no `dev setup`) and write only the host keys.
  local gd="$HOME/Projects/ginger-dev"
  if [[ ! -d "$gd" ]] && need_cmd gh && gh auth status >/dev/null 2>&1; then
    echo "Cloning ginger-dev for the box list and host keys"
    gh repo clone ruttydm/ginger-dev "$gd" -- -q || true
  fi
  if [[ -x "$gd/bin/dev" ]]; then
    "$gd/bin/dev" box trust rz >/dev/null || echo "Could not write ginger-dev known_hosts; run: $gd/bin/dev box trust rz" >&2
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
  # As with RFinance, only install the local widget when its private source is present.
  local dashboard="$HOME/Projects/bwb-cloud/apps/dashboard/install.sh"
  if [[ -x "$dashboard" ]]; then
    "$dashboard" --bar || echo "Dashboard install failed. Run $dashboard --bar by hand." >&2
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
  # T3 Code app on a laptop that is not a dev box: link it to every box's T3 so
  # their sessions show here, and renew the 30-day links weekly.
  if need_cmd t3 && [[ ! -f "$HOME/.config/ginger-dev/box" && -f "$HOME/.config/systemd/user/ginger-t3-link.timer" ]]; then
    "$HOME/.local/bin/ginger-t3-link" || echo "Some T3 boxes were not linked (offline?); the weekly timer retries." >&2
    systemctl --user daemon-reload
    systemctl --user enable --now ginger-t3-link.timer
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
    linux_pkgs=(bash hypr pipewire ghostty-linux wallpaper tailscale omarchy rclone thunderbird)
    # ThinkPad X1 hardware: dock monitor layout, Intel SOF speaker profile,
    # the MX Master logid config and Cua (its Hyprland plugin is x86_64 only).
    if [[ "$profile" == thinkpad ]]; then
      linux_pkgs+=(hypr-tp pipewire-sof logiops cua)
    fi
    echo "Profile: $profile ($arch)"
    echo "Setting up Linux packages: ${linux_pkgs[*]}"
    install_linux_packages
    prepare_thunderbird_stow
    stow_packages "${linux_pkgs[@]}" || stow_status=$?
    remove_hey_basecamp
    enable_rclone_mounts
    install_omarchy_control
    install_icloud_apps
    install_genoffice || echo "GenOffice install failed." >&2
    install_timezone_autoupdate
    ensure_bash_aliases
    if [[ "$profile" == thinkpad && -x "$HOME/.local/bin/cua-setup" ]]; then
      cua-setup
      cua-build-hyprland || echo "Cua observation is installed; plugin build needs a matching native profile. See cua/README.md." >&2
    fi
    if [[ "$profile" == thinkpad ]] && need_cmd omarchy; then
      omarchy pkg aur add logiops || true
    fi
    if [[ "$profile" == thinkpad ]] && need_cmd logid && [[ -f "$HOME/.config/logid.cfg" ]]; then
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
      # Zen everywhere; the MacBook defaults to Vivaldi instead.
      echo "Installing Zen Browser"
      omarchy install browser zen
      if [[ "$profile" == apple ]]; then
        install_vivaldi || echo "Vivaldi build failed; Zen stays the default." >&2
      else
        omarchy default browser zen
      fi
      if [[ ! -d "$HOME/.config/omarchy/themes/netrunner" ]]; then
        echo "Installing Pierre-Aoki Netrunner theme"
        omarchy theme install https://github.com/Pierre-Aoki/omarchy-netrunner-theme
      fi
      echo "Installing extra Omarchy plugins"
      install_omarchy_extra_plugins
    fi
    install_thunderbird_bridge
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
if [[ "$os" == Linux && -x "$root/bin/omarchy-config-drift" ]]; then
  echo
  echo "Omarchy configs this machine is missing or has older copies of:"
  "$root/bin/omarchy-config-drift" || true
fi
if [[ "$os" == Linux ]]; then
  echo "To play through the Office HomePods, pick 'Office' in the volume mixer (the stereo-pair leader, not 'Office (2)')."
fi
exit "$stow_status"
