//! Desktop notifications and the optional chime.
//!
//! Omarchy's notification daemon is Quickshell, which implements the standard
//! `org.freedesktop.Notifications` D-Bus service. Every application talks to
//! that service the same way, either through libnotify (`notify-send`) or a
//! thin wrapper. Omarchy also ships `omarchy-notification-send`, a richer
//! client that renders glyphs, images, and actions in the shell's own toast.
//!
//! Omabits prefers the Omarchy helper when it is installed and falls back to
//! plain `notify-send` everywhere else. The chime is played separately because
//! the Omarchy toast itself is silent.

use std::path::Path;
use std::process::{Child, Command};

const APP_NAME: &str = "Omabits";
const ICON: &str = "omabits";
const EXPIRE_MS: &str = "8000";

/// Sends a desktop notification, using the best client available.
///
/// The child process is reaped on a helper thread so the interface never
/// blocks and no zombie processes accumulate.
pub fn notify(title: &str, body: &str) {
    if spawn_omarchy(title, body) {
        return;
    }
    spawn_notify_send(title, body);
}

/// Plays `path` with the first audio player that exists on the system.
///
/// Missing players and missing files are ignored: a silent desktop is better
/// than a failed notification.
pub fn play_sound(path: &Path) {
    if !path.is_file() {
        return;
    }
    let file = path.as_os_str();

    let mut pipewire = Command::new("pw-play");
    pipewire.arg(file);
    if spawn(pipewire) {
        return;
    }

    let mut pulse = Command::new("paplay");
    pulse.arg(file);
    if spawn(pulse) {
        return;
    }

    let mut mpv = Command::new("mpv");
    mpv.args(["--no-video", "--really-quiet"]).arg(file);
    if spawn(mpv) {
        return;
    }

    let mut canberra = Command::new("canberra-gtk-play");
    canberra.arg("--file").arg(file);
    if spawn(canberra) {
        return;
    }

    let mut ffplay = Command::new("ffplay");
    ffplay
        .args(["-nodisp", "-autoexit", "-loglevel", "quiet"])
        .arg(file);
    let _ = spawn(ffplay);
}

fn spawn_omarchy(title: &str, body: &str) -> bool {
    let mut command = Command::new("omarchy-notification-send");
    command
        .arg("--app-name")
        .arg(APP_NAME)
        .arg("-i")
        .arg(ICON)
        .arg("-t")
        .arg(EXPIRE_MS)
        .arg("-u")
        .arg("normal")
        .arg(title)
        .arg(body);
    spawn(command)
}

fn spawn_notify_send(title: &str, body: &str) {
    let mut command = Command::new("notify-send");
    command
        .arg("-a")
        .arg(APP_NAME)
        .arg("-i")
        .arg(ICON)
        .arg("-t")
        .arg(EXPIRE_MS)
        .arg(title)
        .arg(body);
    let _ = spawn(command);
}

fn spawn(mut command: Command) -> bool {
    match command.spawn() {
        Ok(child) => {
            reap(child);
            true
        }
        Err(_) => false,
    }
}

fn reap(mut child: Child) {
    std::thread::spawn(move || {
        let _ = child.wait();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_sound_file_is_silently_ignored() {
        play_sound(Path::new("/nonexistent/omabits/no-such-sound.oga"));
    }
}
