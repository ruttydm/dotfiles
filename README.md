# dotfiles

Public, deliberately small dotfiles managed with [GNU Stow](https://www.gnu.org/software/stow/).

## New machine

Clone, then run the installer. It installs missing system packages, links the right configs for this OS, and on Linux installs Zen as the default browser, sets Ghostty as the terminal, and restarts PipeWire so HomePods show up as speakers.

```sh
git clone https://github.com/ruttydm/dotfiles.git ~/Projects/dotfiles
~/Projects/dotfiles/install.sh
```

| Machine | What the script installs | What it links |
|---|---|---|
| macOS | `stow` (Homebrew) | `ghostty`, `herdr` |
| Omarchy / Arch, any laptop | `stow`, `pipewire-zeroconf`, `ghostty`, `jq`, `rclone`, `mosh`, Zen Browser | `bash`, `hypr`, `pipewire`, `ghostty-linux`, `wallpaper`, `tailscale`, `omarchy`, `rclone`, `thunderbird`, `ginger` |
| + ThinkPad X1 (`thinkpad` profile) | logiops (AUR), Omarchy Control, Cua | `hypr-tp`, `pipewire-sof`, `logiops`, `cua` |

The installer picks the profile from the hardware: `apple` (Asahi MacBook, `/proc/device-tree/model`), `thinkpad` (DMI), otherwise `generic`. Only `thinkpad` gets the ThinkPad hardware packages; the Mac's display scaling, trackpad and audio already work out of the box. Force one with `DOTFILES_PROFILE=thinkpad ./install.sh`. Omarchy Control is skipped on anything but x86_64, because upstream only builds it for x86_64.

A fresh Omarchy writes its own copy of some managed files (`~/.config/hypr/input.lua`, `~/.config/ghostty/config`, ...). When that copy is still byte-for-byte Omarchy's template, the installer moves it aside as `<file>.omarchy-default` and links this repo's file. A file you have changed is never moved: Stow stops on it and you merge by hand.

On Linux, pick **Office** in the volume mixer to play through the HomePod stereo pair. Do not pick **Office (2)**; that is the pair member, not the leader. The installer also clones [Pierre-Aoki Netrunner](https://github.com/Pierre-Aoki/omarchy-netrunner-theme) into `~/.config/omarchy/themes/netrunner` if it is missing (`omarchy theme install`, not Stow).

You can re-run `./install.sh` any time. It is safe if things are already installed. If a file already exists (for example Omarchy already wrote a Herdr config), the script skips that package instead of overwriting it.

## Packages

- `cua` — ThinkPad only (the Hyprland plugin is built for x86_64). Cua desktop driver, shared user service, Codex/Claude/Grok MCP integration, and the Omarchy-packaged Hyprland input plugin. See [setup, verification, and limitations](cua/README.md).
- `bash` — Linux Bash aliases, loaded from `~/.bash_aliases` by `~/.bashrc`. `cl` launches `claude --dangerously-skip-permissions`, leaving Omarchy's `cy` (Codex), `cx` (Claude auto mode), and `a` (default agent) aliases intact. The installer adds the source line without replacing your existing Bash configuration.
- `ghostty` — macOS Ghostty config. Follows macOS Automatic appearance (Vesper in Dark, Gruvbox Light in Light). Do not Stow this on Linux.
- `ghostty-linux` — Omarchy Ghostty config at `~/.config/ghostty/config`. Includes Omarchy theme colors so `omarchy theme set` still works. Click-to-open links work (unlike Foot).
- `herdr` — Mac Herdr config. Do not Stow this on Omarchy: that machine keeps Omarchy's local Herdr keymap.
- `hypr` — Omarchy Hyprland input overrides shared by every laptop: Omarchy 4.6's `input.lua` template plus the three-finger gestures and the MX Master rule. Gestures: left/right drag the workspaces along under the fingers and slide like macOS Spaces (flick to commit, or pass halfway; Omarchy 4.6 jumps instead and turns the workspace animation off), **up** toggles the workspace overview, **down** closes the overview when it is open and otherwise toggles the AI console (it drops in from the top). The Omarchy menu is Super+Space only.
- `hypr-tp` — ThinkPad only. The X1 Carbon dock layout (HDMI Philips left, USB-C Dell primary in the middle, laptop right at scale 1.25). XREAL 1S glasses are matched by description, not port (they also come up as DP-2), and sit directly above the laptop at 1920x1200@120, scale 1.25. Other machines keep Omarchy's own `monitors.lua`.
- `pipewire` — Linux only. Turns on AirPlay discovery so HomePods appear as audio outputs.
- `logiops` — ThinkPad only. MX Master 3S button and thumb-wheel mapping for `logid` (gesture button: tap Omarchy menu, left/right workspace, up scratchpad, down fullscreen; thumb wheel volume). Installed to `/etc/logid.cfg` by `install.sh`.
- `pipewire-sof` — ThinkPad only. Intel SOF HDA puts Speaker and Headphones in exclusive profiles; this WirePlumber hook keeps the laptop speakers selectable. Does nothing on other audio hardware.
- `wallpaper` — Linux only. A user systemd timer that rotates the current Omarchy theme's still wallpapers every 15 minutes. The next image is chosen by pushing CSPRNG noise through Lorenz, logistic, Ikeda, Weyl, Arnold, and Blum–Blum–Shub maps, then taking the orbit modulo the wallpaper count (skipping the current still). Preview with `omarchy-wallpaper-orbit --dry-run`. Stop with `systemctl --user disable --now omarchy-wallpaper-orbit.timer`.
- `tailscale` — Linux only. Turns on Tailscale SSH so other devices on the tailnet can `ssh` in, and opens TCP/22 on `tailscale0` only (not public Wi-Fi). `install.sh` runs `enable-tailscale-ssh` when Tailscale is already logged in. A post-boot hook re-asserts `tailscale set --ssh`. Re-run with `enable-tailscale-ssh`.
- `rclone` — Linux only. Live mounts for Google Drive personal, Ginger Media Google Drive, OneDrive personal, and iCloud Drive under `~/Cloud`, bookmarked in Files. A mount starts only after its remote exists. `~/.config/rclone/rclone.conf` holds the tokens and stays on the machine.
- `thunderbird` — Linux only. Links the Thunderbird AI Bridge user service (`tb-bridge.service`, localhost ports 7700 and 7701). `install.sh` installs `thunderbird-cli` and `thunderbird-cli-bridge` 1.2.0 under `~/.local`, and puts add-on 2.2.0 into the profile Thunderbird opens. `~/.config/thunderbird-cli/` (mode 0700) holds the bridge token in files mode 0600. That token is created on the machine and is not in this repo. Agents can draft; they cannot send unless you turn that on in the add-on's options.
- `omarchy` — Linux only. HEY and Basecamp are removed from the launcher. Super+Shift+E opens Thunderbird mail and Super+Shift+C opens its calendar; Super+Shift+Alt+E stays unbound. Thunderbird is the default mail app. An update copies the HEY and Basecamp launchers back, so `install.sh` and a post-update hook remove them again and put those Thunderbird keys back. Status bar: battery percentage next to the icon, and a clock with seconds (`Wed HH:mm:ss`). Away from home the same clock adds Brussels time (`· BRU 08:20`); open it for both clocks and how many hours apart they are. The local side is the system timezone. `omarchy-timezone-auto` sets that from the public IP when a physical network comes up, so it follows travel, and ignores Tailscale and other tunnels. The same trip updates the Nimbus weather pill (`omarchy-weather-here`) from the fixed place saved in Omarchy. Light and dark follow sunrise and sunset at that place (`omarchy-appearance-auto`), not the system timezone. Day is Canopy, night is Gruvbox, unless you change those names in `~/.config/omarchy/appearance-auto.json`. The sun or moon on the bar switches it; right-click follows the sun again. `install.sh` installs the NetworkManager dispatcher that runs it (needs sudo once). Middle-click the clock still opens the manual timezone list. The clock is a local clone of the built-in widget (`ruttydm.clock`) because the stock clock only updates once a minute. Right-click the battery still toggles the percentage. Right-click the clock still cycles formats, which drops the seconds until you cycle back.

Netrunner is not a Stow package. On Omarchy, `install.sh` runs `omarchy theme install https://github.com/Pierre-Aoki/omarchy-netrunner-theme` if `~/.config/omarchy/themes/netrunner` is missing. That clone is Omarchy-managed so theme updates stay `omarchy theme update`.

Third-party Omarchy plugins are not Stow packages. On Omarchy, `install.sh` clones [Which Key](https://github.com/huacnlee/omarchy-which-key) with `omarchy plugin add --enable --yes` if it is missing, and turns on Which Key Super-hold integration. [omarchy-overview](https://github.com/AyushKr2003/omarchy-overview) is the Mission Control overlay, toggled with a three-finger swipe up (or Ctrl+Up); three-finger swipe down (or Ctrl+Down) toggles the agent console (`qconsole`), and swiping the opposite way while either is open closes it. Ctrl+Left/Right switch workspaces like the sideways swipe. `install.sh` clones it and adds the menu entry point this Omarchy requires; `shell.json` enables it. Leave that manifest edit in place: `omarchy plugin update omarchy-overview` cannot fast-forward over it until upstream ships the entry point. Thunderbird is installed from Arch when it is missing, and it is set as the handler for `mailto`. The AI Bridge CLI and add-on are installed by the `thunderbird` package above. Omamail is not installed. The Omaherdr bar widget is no longer installed: herdr sessions are not used on the laptop, and agent activity is on the tailnet widget instead. On a machine that still has it, `omarchy plugin disable njpatel.omaherdr` takes it off the bar. Plugin updates stay `omarchy plugin update`. Bar order lives in `shell.json`, not in a later `plugin enable --after`. On the left, after the workspaces, the tailnet chip (this machine's CPU and memory, then each fleet box) and the Gingerscape pickaxe sit before the optional Bowerbird widget and the RFinance quote ticker. In the middle sit the indicators (only while one is on), the seconds clock, the weather and the sun/moon theme switch. The right side runs from the tray (Superwhisper) and Agents through sound (volume, then the MV7+ and camera while they are in use), connections (Bluetooth, Wi-Fi, Tailscale), and power (display, battery), ending with the update notice and the keyboard layout, which show only when there is an update or a second layout. Which Key stays on Super-hold without a bar icon, and the Elsewhen world clock is gone: the clock's BRU suffix and its panel cover it. On a MacBook with a notch, Omarchy draws the middle group beside the right side instead of under the notch, so the whole right half has to fit in about 780 px; that is why the clock shows `Wed`, not `Wednesday`. The seconds clock is the exception: `omarchy` stows a local clone of the built-in clock, because that widget has to tick every second. If Omarchy has already written `~/.config/omarchy/shell.json`, move that file aside before Stow can link this one.

The bird in the left bar is `ruttydm.bowerbird`. The Ginger installer runs
`~/Projects/bwb-cloud/apps/dashboard/install.sh --bar` when the private checkout is present.
The demo shows running/queued counts. Click for activity and page shortcuts, or right-click
to toggle the dashboard. The widget and launcher live in the private checkout.
The layout entry is dormant on machines without the plugin.

The pickaxe in the left bar is `ruttydm.gingerscape`: how many T3 Code sessions and helpers are at work on every box, with a yellow mark when one needs you. Click for the list, where a click opens that session in T3. Right-click (or `m` in the list) opens the map, a native app in [`apps/gingerscape`](apps/gingerscape/README.md). Install that with `apps/gingerscape/scripts/install.sh`; `install.sh` does not. The widget starts no process: it reads the small file that the app's `gingerscape` user service keeps, every two seconds, and it takes no room on a machine without that file.

The CPU and memory figures are a local widget, `ruttydm.tailnet`. This machine's CPU and memory come from `/proc` every two seconds without starting any process. After them the bar names each fleet box (servers, tag `tag:server`, and every box in ginger-dev's `boxes.toml` other than this one), a few characters each: `rz󰏤 pi`. The colour is the state. The name is in the theme's urgent colour when the box is offline, its disk is at 90% or more, swap at 80% or more, or memory at 95% or more. It is bold while T3 agents work there, and dimmed when the box is quiet. An accent 󰏤 follows a box with an agent waiting for you. This machine is named only when it has a problem or an agent waiting. The reasons (`rz swap 98%`, `pi offline`), the agent counts and failing pull requests are in the tooltip and the dropdown. Hover the label for the CPU, memory, every problem and every box's agents. The numbers come from each box's `https://<box>/stats.json`, which ginger-dev serves on the tailnet only and which carries `agents: {working, waiting, done}` and `ci: {failing}` from that box's T3. Each box works those out itself in `dev refresh` (one read-only SQL query every 2 minutes, a few milliseconds; CI state comes from T3's own pull-request snapshots, so no `gh`).

The widget never sends a notification; trouble is only a colour on the bar. It is built to stay light. With the dropdown closed it runs:

- `/proc/stat` and `/proc/meminfo`, read in-process every two seconds;
- every 60 seconds (`pollSeconds` in `shell.json`), one in-process HTTPS GET of each fleet box's `stats.json` (about 400 bytes, capped at 64 KB, 8-second timeout) and a read of `~/.local/state/ginger-dev/agents.json` for this machine. No process is started for these;
- `omarchy-tailnet-stats` (Tailscale's device list, plus this machine's disk and temperature), once at start and then every 30 minutes.

A box is offline only after two failed polls in a row, and is then retried every 5 minutes until it answers. What the bar shows for a box changes only when two polls in a row agree, both ways, so a lost request or a number hovering at a limit never flashes the bar. While the dropdown is open the collector also runs every 15 seconds (`refreshSeconds`).

Click the label for a dropdown of every device on the tailnet. Phones, tablets and Mullvad exit nodes are left out. Devices are grouped as servers, dev boxes (matched by Tailscale IP) and other devices. Each online dev box shows CPU, memory and swap meters, load, disk, temperature and uptime, and a line with its agents (`3 working · 1 waiting · 2 done · 1 PR failing`); a red line under the title lists every problem, and the number that breaks a limit is red. Done means a T3 turn finished in the last hour in a thread nobody has opened since. Offline devices are greyed out with when they were last seen; an offline fleet box stays readable and red. Click a dev box to open its dashboard, a meter to open that chart, the agents line to open the box's T3 (`https://t3.<box>.afai.cc`), or this machine to open btop. Right-click the bar label also opens btop. In the dropdown, arrow keys move, Enter opens, `t` opens the selected box's T3 and `r` refreshes. A new dev box shows up by itself: add it to `boxes.toml` and run `dev setup` on it. Tests: `node --test tests/*.test.js` and `python3 -m unittest discover -s tests`.

The Agents bar stays the built-in `omarchy.agents` panel. Fireworks is turned off. [omarchy-spacexai-usage](https://github.com/jexmarc/omarchy-spacexai-usage) is a service plugin (no second icon) that adds SuperGrok and Cursor tabs from the logins already on the machine. The GLM Coding Plan tab comes from the Z.AI collector in [agent-usage-plus](https://github.com/viganogabriele/agent-usage-plus), installed under `~/.local/share/agent-usage-plus-collectors` and refreshed by the `omarchy-zai-usage` user timer. Only `zai` is collected, so it does not overwrite the Cursor record. Tab labels are rewritten to one word (Claude, Codex, Grok, Cursor, GLM) after each record lands, so the stock panel is not forked. Antigravity's tab needs a workaround on Omarchy 4.6: agy 1.5 keeps its sign-in under keyring username `antigravity-unified`, and the stock collector only looks up `antigravity`. `install.sh` stores a copy under the old name; the collector then asks `agy -p /usage`, which uses agy's own sign-in. Re-run `./install.sh` after signing in to agy again. The API key is not in this repo: `omarchy-zai-usage-auth` copies a working key into `~/.config/omarchy/agent-usage-plus/collectors.json` (mode 600) from the environment, ginger-dev's `zai` credential bundle (`~/.config/ginger/creds/zai.env`, which `bash` also loads for omp), `~/Projects/kosmokrator/.env`, or `~/Projects/opencompany/.env`.

On the MacBook (`apple` profile) the default browser is Vivaldi instead. Arch Linux ARM has no Vivaldi package, so `install.sh` builds it with `makepkg` from Arch's own recipe (`gitlab.archlinux.org/archlinux/packaging/packages/vivaldi`), which takes Vivaldi's official aarch64 build pinned by sha512. System updates do not touch it: re-run `./install.sh` to rebuild it when Arch's recipe has a newer version. Zen stays installed there.

Zen is not a Stow package. On Omarchy, `install.sh` runs `omarchy install browser zen` and `omarchy default browser zen` so new machines get the same keyboard-first browser with vertical tabs and Spaces. Chromium stays installed for Omarchy web apps.

Omarchy Control and iCloud for Omarchy (Notes, Photos, Find My, Reminders) are installed by `install.sh` from pinned upstream installers. Sign-in is done by hand. iCloud Drive's own full download stays off. Files use the rclone mount.

The repository contains configuration only. Runtime state, logs, sockets, credentials, session data, and machine-local backups are not included. `install.sh` is what installs the extra Arch/Homebrew packages a new machine needs.

## GenOffice

[GenOffice](https://github.com/genspark-ai/genoffice) is the office suite for documents that agents write: its `genoffice` CLI and MCP server let Claude Code or Codex create and edit real .docx, .xlsx and .pptx files. On x86_64, `install.sh` installs `genoffice-bin` from the AUR, which repackages the official release.

The AI is GLM 5.4 through Z.ai's coding-plan endpoint (`api.z.ai/api/coding/paas/v4`), the one omp uses. `install.sh` writes `~/.config/GenOffice/ai-settings.json` when it is missing; the file names the `ZAI_API_KEY` variable instead of holding the key. `genoffice-app` (the launcher entry) loads that from `~/.config/ginger/creds/zai.env` before starting GenOffice, so start it from the launcher, not by running `/opt/GenOffice/genoffice` directly.

There is no official arm64 Linux build yet (upstream merged the packaging in genoffice#2474 but has not released it), so on the MacBook build it from source until the next release ships one. It takes about 10 minutes and needs `rust` from Arch:

```sh
git clone --depth 1 --branch v<version> https://github.com/genspark-ai/genoffice.git ~/Projects/genoffice
cd ~/Projects/genoffice && npm ci
(cd apps/sheets/native/xlsx-engine && cargo build --release --bin xlsx-sidecar)
npm run notices && npm run build:all
cd apps/shell && npx electron-vite build && GENOFFICE_LINUX_ARM64=1 npx electron-builder --linux dir --arm64
rm -rf ~/.local/opt/GenOffice && cp -a release/linux-arm64-unpacked ~/.local/opt/GenOffice
ln -sf ~/.local/opt/GenOffice/resources/cli/genoffice ~/.local/bin/genoffice
for s in 16 32 48 64 128 256 512; do install -Dm644 build/icons/${s}x${s}.png ~/.local/share/icons/hicolor/${s}x${s}/apps/genoffice.png; done
```

Then run `install.sh` (or stow `omarchy`) for the launcher entry and the GLM settings.

## Ginger dev boxes

The `ginger` package (Linux only) is for working on Ginger's dev boxes from this laptop. Agent sessions and projects live on rz and pi; this machine is the screen.

| Key or command | What it does |
|---|---|
| `Super+Alt+R`, `rz` | Terminal on rz, attached to its persistent herdr session. Uses mosh when rz has `mosh-server`, so typing echoes locally on a slow link and the session survives sleep and network changes. Without herdr it falls back to `tmux new -A -s main`, then a login shell. |
| `Super+Alt+P`, `rpi` | The same on pi, over SSH. The command is `rpi` because `pi` is the pi coding agent. |
| `rz CMD…`, `rpi CMD…` | Run one command there in a login shell, for example `rz dev ls`. |
| `Super+Alt+T`, `t3o [box]` | Open T3 on rz (or the named box) in the default browser. |
| `Super+Alt+D` | The Ginger panel: recent projects on every box, newest activity first, and CPU and memory charts for tp, rz and pi. Type to filter; Enter or a click opens the project in the default browser; a click on a box opens its dashboard. |
| `Super+B` | Toggle the Bowerbird demo when installed. Its own settings control startup. |
| `Super+Alt+M` | RFinance: the personal portfolio app. It is the `ruttydm.rfinance` plugin, which lives in the private ginger-hq repo (`apps/rfinance`); `install.sh` runs its installer when ginger-hq is checked out. Its bar pill is the quote ticker (it replaced the Stocks widget): a click opens quotes and charts, Super+Alt+M the app. |
| `ginger-t3-link` | Links this laptop's T3 Code app to the T3 on every box in ginger-dev's `boxes.toml`, at the box's `[t3] access`, so their sessions show up in the app. Only on a laptop that is not a dev box (a box uses `dev box link`). A link lasts 30 days; the weekly `ginger-t3-link.timer` renews any with 7 days or less left (`--force` pairs again now). Pairing codes go from the box straight into `t3 environment link` and are never printed. pi takes SSH keys only, so its code is asked for through rz. |
| `ssh rz`, `ssh pi` | One shared connection per box for 10 minutes (`~/.ssh/config`): later `ssh`, `scp`, `git` and mosh skip the handshake. Keepalive every 30 s, compression on. Host keys come from ginger-dev's `~/.config/ginger-dev/known_hosts`. |

The Ginger panel is an Omarchy overlay plugin, `ruttydm.ginger` (in the `omarchy` package, enabled in `shell.json`). It is not kept loaded: the shell creates it when Super+Alt+D opens it and destroys it on close, so nothing of it runs while it is closed. Everything it shows is what each box already serves on the tailnet and rewrites every two minutes in `dev refresh`: `https://<box>.afai.cc/status.json` for projects and their last activity (a worktree counts toward its project), `/history.json` for the six-hour charts, and `/stats.json` for the live CPU and memory figures. This machine reads `/proc` instead, with the tailnet widget's parsers. The panel fetches in-process (no `ssh`, no `dev ls`, no process at all), about 15 KB compressed, and only when its cache in `~/.cache/ginger-panel.json` is over two minutes old; it opens on the cached copy straight away. Ctrl+R fetches again. Nothing contacts tp from rz.

Pushes sent with `dev notify` from any box reach the desktop only when they matter. `ginger-ntfy-desktop` (one user service) holds the `rutger` topic's stream open on `https://ntfy.rz.afai.cc` and shows a push only at priority 4 or 5 (`dev notify --priority high` or `urgent`), or when it carries the `desktop` tag. Priority 5 stays until dismissed. Clicking a push that carries a link opens it. Everything else goes to a log instead: lower priority, the same title and text again within 10 minutes, or a push older than an hour by the time it arrives. `ginger-ntfy-desktop log` shows the last 20. A reconnect resumes after the last message it handled, so nothing is shown twice. Change the threshold in `~/.config/ginger-ntfy-desktop.conf`; it is read again on the next push, so no restart is needed:

```ini
min_priority=4      # 3 also shows default-priority pushes; 5 only urgent ones
desktop_tag=desktop # pushes with this tag always show
```

The service runs at `Nice=19` with idle IO priority and `MemoryMax=48M`. It reconnects by itself, backing off from 5 seconds to 5 minutes, and systemd restarts it with a backoff of 10 seconds up to 10 minutes. Logs: `journalctl --user -u ginger-ntfy-desktop`.

`install.sh` also sets `git config --global init.defaultBranch main`, appends `require("hypr.ginger")` to `~/.config/hypr/bindings.lua`, and links `dev` into `/usr/local/bin` (sudo), because Tailscale SSH runs remote commands with a bare `PATH` and no shell setup.

## Bringing an older Omarchy machine up to date (the ThinkPad)

The ThinkPad was installed before Omarchy 4.5. Omarchy updates its own files in `/usr/share/omarchy`, but never adds or replaces files in `~/.config` that a newer release ships. The shared files in this repo (`hypr/input.lua`, `omarchy/shell.json`) are now Omarchy 4.6's templates with only our changes on top, so linking them brings those up to date too.

```sh
cd ~/Projects/dotfiles
git pull --ff-only
bin/omarchy-config-drift            # what is missing, what differs, what dotfiles manages
bin/omarchy-config-drift --apply    # copy in only the missing files; nothing is overwritten
./install.sh                        # detects the thinkpad profile; re-links everything
hyprctl reload
```

For each file listed as changed, compare it (`diff /usr/share/omarchy/config/<path> ~/.config/<path>`). Take Omarchy's copy with `omarchy-refresh-config <path>`, which keeps yours as `<file>.bak.<time>`. `install.sh` prints the same report at the end.

On the bar, Nimbus gave way to the stock `omarchy.weather` widget, which reads the same `weather.json` that `omarchy-weather-here` writes. Put `io.github.ruttydm.nimbus` back in `centerEnd` once Nimbus is on GitHub, so both laptops can install it.

## Daily workflow

On the machine where you make a change:

```sh
cd ~/Projects/dotfiles
git pull --ff-only
$EDITOR herdr/.config/herdr/config.toml
herdr config check
git diff
git add herdr/.config/herdr/config.toml
git commit -m "chore: update herdr config"
git push
```

Then on another machine:

```sh
cd ~/Projects/dotfiles
git pull --ff-only
./install.sh
```

Editing a file that is already linked usually does not need a re-run, because the live path is a symlink into this repo. Re-run `install.sh` after files are added, removed, or moved, and after cloning onto a new machine. Ghostty reloads on macOS with `Cmd+Shift+,`; Herdr reloads with `Ctrl+B`, then `Shift+R`.

## How Stow works

Each top-level directory is a package whose contents mirror paths below your home directory. Stow creates symlinks from those home-directory paths back into this repository:

```text
~/Projects/dotfiles/herdr/.config/herdr/config.toml
                         ↓ stow herdr
~/.config/herdr/config.toml
```

The live file and the repository file are therefore the same configuration.

The repository uses `--no-folding` in `.stowrc`, so Stow creates file-level links instead of replacing whole configuration directories. That leaves application-owned runtime files alongside the managed configuration.

Stow refuses conflicting real files rather than silently overwriting them. If `install.sh` stops on a conflict, review or back up the existing file, then re-run. Avoid `stow --adopt` unless you intentionally want the machine's current file copied into the repository.

Preview without changing anything:

```sh
cd ~/Projects/dotfiles
stow --simulate --verbose=2 --target="$HOME" bash hypr pipewire ghostty-linux wallpaper tailscale omarchy rclone thunderbird ginger   # Linux
stow --simulate --verbose=2 --target="$HOME" hypr-tp pipewire-sof logiops cua   # + ThinkPad
stow --simulate --verbose=2 --target="$HOME" ghostty herdr                 # macOS
```

## Remove links

```sh
cd ~/Projects/dotfiles
stow --delete --target="$HOME" ghostty herdr                      # macOS
stow --delete --target="$HOME" bash hypr pipewire ghostty-linux wallpaper tailscale omarchy rclone thunderbird ginger  # Omarchy / Arch
stow --delete --target="$HOME" hypr-tp pipewire-sof logiops cua   # + ThinkPad
```

Deleting Stow links does not delete the tracked files in this repository.
