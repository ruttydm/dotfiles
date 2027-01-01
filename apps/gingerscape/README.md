# Gingerscape

Every T3 Code session on every machine, as people at work on a small low-poly map. A new map is made each day and grows with the work. It is a native Linux app, written in Rust with [Rune](https://github.com/anomalyco/rune).

- **Place:** each project has its own town. It grows with what was done there today.
- **Outfit:** the model. Opus is an orange wizard, Fable a white one, Sonnet and Haiku wear a brown cap, Gemini is a blue knight, GPT a green ranger, Grok a viking, and GLM wears a straw hat.
- **Pose:** the state. They mine (commands), build (file edits), craft (other tools), study at a stone (thinking), scout (searching), fish (watching a pull request), sit at a fire (waiting), wave with a yellow "!" (needs you), or sleep. A gravestone means the session failed.
- **Smaller people** are a session's running helpers.

Click someone for their card, double-click to open the session in T3. Drag to move, scroll to zoom, Shift+drag to turn. Keys: `j`/`k` next and previous, `Enter` open in T3, `l` list, `0` whole map, arrows turn and zoom.

## Install

```sh
scripts/install.sh                 # builds here, needs Rust
scripts/install.sh --binary FILE   # uses a build from another machine
```

It installs `~/.local/bin/gingerscape`, a launcher entry and a user service, and starts the service. Put the other machines in `~/.config/gingerscape/boxes`, one SSH host per line, then run `systemctl --user restart gingerscape`. SSH must work without a prompt, and each machine needs `python3`. The bar widget is `ruttydm.gingerscape` in the `omarchy` package. `scripts/install.sh --remove` takes it all off.

## How it works

`gingerscape feed` (the service) pipes `assets/collect.py` to `python3` here and, over SSH, on each box. The script opens T3's own database read-only, prints a line when something changes, and ends when the connection does. Nothing is installed or written on the boxes. The feed merges the lines into `$XDG_RUNTIME_DIR/gingerscape/state.json` (mode 0600), which the window and the bar read. `gingerscape status` prints it. Session titles stay on your machines.

T3's database is not a public interface, so an update can change it. The map then says the box isn't answering, with the reason in the tooltip, and `collect.py` is the file to fix.

```sh
cargo test --locked && cargo clippy --all-targets --locked
cargo run -- --scene day --snap day.png --at 3      # a picture without a window; scenes are in src/main.rs
```

The font is [Jersey 15](https://fonts.google.com/specimen/Jersey+15) (OFL, `assets/OFL.txt`).
