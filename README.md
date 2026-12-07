# Omabits

A minimalist, keyboard-first habit tracker and calendar built for
[Omarchy](https://omarchy.org). Flat dark surfaces, crisp 1px rules, zero window
decorations, and a hand-drawn schedule that stays out of the way.

![Preview Image](/assets/preview.png)

---

## Overview

Omabits is a small native desktop app written in Rust with `egui`/`eframe`. It
keeps two things in one place:

1. **Habits** — rituals you repeat on chosen weekdays, with completion history
   and current/longest streaks.
2. **Calendar blocks** — one-off slices of time you reserve on a day.

The interface has no toolbar clutter and no settings dialog. Habits live in the
left rail, the calendar fills the rest of the window, and every action is one
keystroke (or one click) away. Colours follow the active Omarchy theme and
reload live when you switch themes.

Data is written to SQLite immediately after every change, so closing the window
never loses work.

## First run

1. Launch `omabits`. The habit rail starts empty.
2. Press `n` to create a habit: give it a name, pick a time and duration, choose
   daily or custom weekdays, and pick an accent.
3. Press `Space` (or click the checkbox) to mark the selected date complete.
4. Press `Tab` for the week view, or click an empty slot / drag across a time
   range on the calendar to reserve a one-off block.
5. Press `?` at any time for the full keyboard reference.

## Features

- **Habit tracking**
  - Name, optional description, accent colour.
  - Daily schedule or specific weekdays.
  - Start time and duration, rendered on the calendar.
  - One-tap/one-key completion for any visible day.
  - Current and longest streak, computed from scheduled days only.
- **Calendar**
  - Day and week views over an hourly grid (06:00–22:00 by default).
  - Recurring habits and one-off time blocks share the same surface.
  - Overlapping items split into lanes automatically.
  - Click an empty slot to quick-create a block, or drag across an empty time
    range to create one with its start and end already filled in.
  - Drag an existing block to move it, drag the bottom edge to resize, and
    double-click to edit.
  - Current-time indicator and today highlighting.
- **Reminders that look native**
  - At the start of a habit or calendar block, Omabits raises a desktop
    notification through the same `org.freedesktop.Notifications` service every
    app uses, preferring Omarchy's own `omarchy-notification-send`.
  - An optional chime plays with the notification.
  - The bundled systemd timer keeps reminders working with the window closed.
  - Completed habits are never announced.
- **Keyboard first**
  - `j`/`k`, arrows, `h`/`l`, paging, `t`, `Tab`, `n`, `e`, `d`, `Space`, `?`.
  - Context-aware: the same key acts on the habit rail or the calendar,
    whichever has focus.
- **Flat, native-feeling chrome**
  - Custom title bar with drag, double-click maximise, minimise, close.
  - No OS decorations, no rounded corners, no shadows.
  - Adwaita Sans for titles and JetBrains Mono for timestamps and streaks, with
    sane fallbacks.
- **Omarchy integration**
  - Reads `colors.toml` from the active Omarchy theme.
  - Hot-reloads the palette when the theme changes.
  - Sends notifications through Omarchy's notification daemon, with a fallback
    to `notify-send` on other desktops.
  - `config.toml` can override individual colours, the visible day range, week
    start, font paths, and reminder behaviour.
- **Local and private**
  - One SQLite file under `~/.local/share/omabits/`.
  - No network access and no telemetry.
  - The reminder timer runs entirely on your machine.

## Requirements

- Linux (tested on Arch Linux with Hyprland/Wayland; X11 also works).
- Rust **1.95+** with Cargo (edition 2024).
- A working OpenGL stack for `glow`.
- Build dependencies for the windowing stack. On Arch:

  ```sh
  sudo pacman -S --needed base-devel libxkbcommon mesa wayland libx11
  ```

- SQLite is compiled in through `rusqlite`'s `bundled` feature; no system
  SQLite package is required.
- Optional fonts (the app falls back gracefully):
  - Adwaita Sans: `/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf`
  - JetBrains Mono Nerd Font:
    `/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf`

## Build and install

From the project directory:

```sh
cargo build --release
install -Dm755 target/release/omabits "$HOME/.local/bin/omabits"
```

To add an entry to the Omarchy app launcher, install the bundled desktop file
and icon:

```sh
install -Dm644 omabits.desktop "$HOME/.local/share/applications/omabits.desktop"
install -Dm644 assets/omabits.svg \
  "$HOME/.local/share/icons/hicolor/scalable/apps/omabits.svg"
update-desktop-database "$HOME/.local/share/applications"
```

Omabits then appears as **Omabits** in the launcher and app menu. The desktop
entry uses `Exec=omabits`, so `~/.local/bin` must be on your `PATH`.

Make sure `~/.local/bin` is on your `PATH`, then run:

```sh
omabits
```

For development:

```sh
cargo run
cargo test
```

## Where data lives

| Item | Path |
| --- | --- |
| Database | `~/.local/share/omabits/omabits.db` (`$XDG_DATA_HOME` is honoured) |
| User config | `~/.config/omabits/config.toml` |
| Theme colours | `~/.config/omarchy/current/theme/colors.toml` or `~/.local/state/omarchy/current/theme/colors.toml` |

The database is created automatically. All mutations are committed immediately;
there is no Save button and no unsaved state.

## Configuration

Everything is optional. Omabits starts with a GitHub-Green-inspired fallback
palette and the defaults below.

```toml
# ~/.config/omabits/config.toml

[general]
day_start = 6          # first visible hour (0–22)
day_end = 22           # last visible hour (day_start+1–24)
week_starts_monday = true

[notifications]
enabled = true         # raise start-time reminders
habits = true          # announce habits at their start time
blocks = true          # announce calendar blocks at their start time
sound = true           # play a chime with each reminder
sound_file = "/usr/share/sounds/freedesktop/stereo/complete.oga"

# Every colour is a #rgb, #rrggbb, or #rrggbbaa string.
# These override values loaded from the active Omarchy theme.
[theme]
background = "#0d1117"
dark_background = "#0a0e14"
darker_background = "#04060a"
lighter_background = "#161b22"
foreground = "#c9d1d9"
dark_foreground = "#8b949e"
light_foreground = "#e6edf3"
bright_foreground = "#f0f6fc"
accent = "#39d353"
selection = "#1f6f43"
muted = "#57606a"
red = "#f85149"
yellow = "#d29922"
orange = "#db6d28"
green = "#39d353"
cyan = "#39c5cf"
blue = "#58a6ff"
magenta = "#bc8cff"
border = "#30363d"
border_soft = "#1d232b"

# Optional explicit font files. Paths may start with ~/.
[fonts]
# sans = "~/.local/share/fonts/AdwaitaSans-Regular.ttf"
# sans_bold = "~/.local/share/fonts/AdwaitaSans-Bold.ttf"
# mono = "/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf"
# mono_bold = "/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Bold.ttf"
```

Colour resolution order:

1. Built-in fallback palette.
2. Active Omarchy theme (`colors.toml`).
3. `[theme]` values from `omabits/config.toml`.

The app checks the modification times of both files about once per second and
reloads fonts and colours when they change.

## Notifications

At the start minute of a habit or calendar block, Omabits sends a desktop
notification and, unless disabled, plays a chime. Delivery uses
`omarchy-notification-send` when present, so the toast matches the Omarchy
shell, and falls back to `notify-send` on any other desktop. Both speak to the
same `org.freedesktop.Notifications` D-Bus service. Completed habits are
skipped.

Reminders do not depend on the window being open. The repository ships a
systemd user timer that runs `omabits --notify` once a minute:

```ini
# systemd/omabits-notify.timer
OnCalendar=*:0/1
```

Install it once:

```bash
install -Dm644 systemd/omabits-notify.service ~/.config/systemd/user/
install -Dm644 systemd/omabits-notify.timer ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now omabits-notify.timer
```

The service runs `%h/.local/bin/omabits --notify`; edit `ExecStart` if the
binary lives elsewhere. `omabits --notify` opens the database, checks what
starts at that minute, delivers it, and exits.

The window and the timer can meet at the same minute, so both claim each
reminder in SQLite before sending. The primary key makes the claim atomic and
only the winner notifies. Moving a block to a new start time arms a fresh
reminder.

To pause everything, run `systemctl --user disable --now omabits-notify.timer`
or set `enabled = false` under `[notifications]`.

## Keybindings

### Anywhere

| Key | Action |
| --- | --- |
| `j` / `↓` | Next habit or calendar item |
| `k` / `↑` | Previous habit or calendar item |
| `h` / `←` | Previous day |
| `l` / `→` | Next day |
| `Page Up` | Previous week |
| `Page Down` | Next week |
| `t` / `Home` | Jump to today |
| `Tab` | Toggle day/week view |
| `Shift` + `Tab` | Switch focus between habits and calendar |
| `n` | New habit (habit focus) or block (calendar focus) |
| `e` / `Enter` | Edit the selection |
| `d` | Delete the selection (asks for confirmation) |
| `Space` | Toggle completion for the selected habit on the selected date |
| `?` | Keyboard reference |
| `Esc` | Close the current overlay |

### Calendar focus

| Key | Action |
| --- | --- |
| `Shift` + `j` / `Shift` + `k` | Move the selected block +15 / −15 minutes |
| `Shift` + `l` / `Shift` + `h` | Move the selected block +1 / −1 day |

### Inside an editor

| Key | Action |
| --- | --- |
| `Enter` | Save |
| `Esc` | Cancel |

### Mouse

| Gesture | Action |
| --- | --- |
| Click a habit row | Select it |
| Click a habit checkbox | Toggle completion for the selected date |
| Double-click a habit | Edit it |
| Click an empty calendar slot | Create a block at the snapped 15-minute slot |
| Drag across an empty calendar slot | Create a block for the dragged start/end range |
| Drag a block | Move it in time (and across days in week view) |
| Drag a block's bottom edge | Resize it |
| Double-click a block | Edit it |
| Click a day header (week view) | Select that day |
| Drag the title bar | Move the window |
| Double-click the title bar | Toggle maximise |
| `+` in the habit rail | New habit |

## Hyprland setup

Omabits draws no OS decorations, so a floating window with the tiling border
looks best. Add these rules to `~/.config/hypr/hyprland.conf`:

```ini
# Float the app, give it a sensible size, and centre it.
windowrulev2 = float,class:^(omabits)$
windowrulev2 = size 1220 790,class:^(omabits)$
windowrulev2 = center,class:^(omabits)$

# Optional launcher bind.
bind = SUPER, B, exec, omabits
```

If you prefer the app tiled, remove the `float`, `size`, and `center` rules.
Omarchy's square corners and 1px borders match the app's own separators.

## Project structure

```text
Cargo.toml        dependencies, Rust version, release profile
src/main.rs       native window setup and eframe entry point
src/ui.rs         custom flat interface, painting, input, overlays
src/models.rs     habit/block domain types, time parsing, streaks
src/db.rs         SQLite schema and immediate-write CRUD
src/config.rs     Omarchy theme loading, palette, fonts, overrides
src/notifications.rs  desktop notifications and the optional chime
src/reminders.rs  shared start-time reminder logic and headless pass
systemd/          user timer and service for closed-window reminders
omabits.desktop   freedesktop launcher entry
assets/omabits.svg  launcher icon
LICENSE           MIT
README.md         this file
```

## Design notes

- **Immediate mode, custom paint.** The calendar, habit rows, title bar, and
  modals are painted directly instead of relying on default widgets, which is
  what keeps the surfaces flat and the padding tight.
- **One selection model.** `Habits` and `Calendar` focus share a single
  selection, so navigation keys behave predictably and the status bar always
  shows what `e`, `d`, and `Space` will act on.
- **Immediate persistence.** A completion toggle or block drag is written to
  SQLite as soon as it happens. There is no in-memory dirty state to reconcile.
- **Theme as data.** The palette is a plain struct loaded from disk; changing
  Omarchy themes never requires restarting Omabits.

## License

MIT. See [LICENSE](LICENSE).
