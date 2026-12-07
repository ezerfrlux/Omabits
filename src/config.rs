//! Theme and configuration loading.
//!
//! Colours are read from the active Omarchy theme first, then optionally
//! overridden by `~/.config/omabits/config.toml`. When neither exists the
//! GitHub-Green-inspired fallback palette keeps the app readable.

use egui::Color32;
use serde::Deserialize;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const APP_DIR: &str = "omabits";
pub const DEFAULT_DAY_START: i32 = 6;
pub const DEFAULT_DAY_END: i32 = 22;
pub const DEFAULT_SOUND_FILE: &str = "/usr/share/sounds/freedesktop/stereo/complete.oga";

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub background: Color32,
    pub dark_background: Color32,
    pub darker_background: Color32,
    pub lighter_background: Color32,
    pub foreground: Color32,
    pub dark_foreground: Color32,
    pub light_foreground: Color32,
    pub bright_foreground: Color32,
    pub accent: Color32,
    pub selection: Color32,
    pub muted: Color32,
    pub red: Color32,
    pub yellow: Color32,
    pub orange: Color32,
    pub green: Color32,
    pub cyan: Color32,
    pub blue: Color32,
    pub magenta: Color32,
    /// Crisp 1px separators.
    pub border: Color32,
    /// Half-step grid lines and other quiet rules.
    pub border_soft: Color32,
}

impl Palette {
    pub fn fallback() -> Self {
        Self {
            background: Color32::from_rgb(0x0d, 0x11, 0x17),
            dark_background: Color32::from_rgb(0x0a, 0x0e, 0x14),
            darker_background: Color32::from_rgb(0x04, 0x06, 0x0a),
            lighter_background: Color32::from_rgb(0x16, 0x1b, 0x22),
            foreground: Color32::from_rgb(0xc9, 0xd1, 0xd9),
            dark_foreground: Color32::from_rgb(0x8b, 0x94, 0x9e),
            light_foreground: Color32::from_rgb(0xe6, 0xed, 0xf3),
            bright_foreground: Color32::from_rgb(0xf0, 0xf6, 0xfc),
            accent: Color32::from_rgb(0x39, 0xd3, 0x53),
            selection: Color32::from_rgb(0x1f, 0x6f, 0x43),
            muted: Color32::from_rgb(0x57, 0x60, 0x6a),
            red: Color32::from_rgb(0xf8, 0x51, 0x49),
            yellow: Color32::from_rgb(0xd2, 0x99, 0x22),
            orange: Color32::from_rgb(0xdb, 0x6d, 0x28),
            green: Color32::from_rgb(0x39, 0xd3, 0x53),
            cyan: Color32::from_rgb(0x39, 0xc5, 0xcf),
            blue: Color32::from_rgb(0x58, 0xa6, 0xff),
            magenta: Color32::from_rgb(0xbc, 0x8c, 0xff),
            border: Color32::from_rgb(0x30, 0x36, 0x3d),
            border_soft: Color32::from_rgb(0x1d, 0x23, 0x2b),
        }
    }

    fn apply_colors(&mut self, colors: &ThemeFile) {
        macro_rules! apply {
            ($field:ident) => {
                if let Some(value) = colors.$field.as_deref().and_then(parse_hex) {
                    self.$field = value;
                }
            };
        }
        apply!(background);
        apply!(dark_background);
        apply!(darker_background);
        apply!(lighter_background);
        apply!(foreground);
        apply!(dark_foreground);
        apply!(light_foreground);
        apply!(bright_foreground);
        apply!(accent);
        apply!(selection);
        apply!(muted);
        apply!(red);
        apply!(yellow);
        apply!(orange);
        apply!(green);
        apply!(cyan);
        apply!(blue);
        apply!(magenta);
    }

    fn apply_overrides(&mut self, overrides: &ThemeOverrides) {
        macro_rules! apply {
            ($field:ident) => {
                if let Some(value) = overrides.$field.as_deref().and_then(parse_hex) {
                    self.$field = value;
                }
            };
        }
        apply!(background);
        apply!(dark_background);
        apply!(darker_background);
        apply!(lighter_background);
        apply!(foreground);
        apply!(dark_foreground);
        apply!(light_foreground);
        apply!(bright_foreground);
        apply!(accent);
        apply!(selection);
        apply!(muted);
        apply!(red);
        apply!(yellow);
        apply!(orange);
        apply!(green);
        apply!(cyan);
        apply!(blue);
        apply!(magenta);
        apply!(border);
        apply!(border_soft);

        if overrides.border.is_none() {
            self.border = mix(self.lighter_background, self.muted, 0.38);
        }
        if overrides.border_soft.is_none() {
            self.border_soft = mix(self.background, self.muted, 0.22);
        }
    }

    /// Accent choices offered by the habit/block editor.
    pub fn swatches(self) -> Vec<Color32> {
        let mut colors = vec![
            self.accent,
            self.blue,
            self.cyan,
            self.magenta,
            self.yellow,
            self.orange,
            self.red,
            self.foreground,
        ];
        colors.dedup();
        colors
    }
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub palette: Palette,
    /// Human-readable source shown in the help overlay.
    pub source: String,
}

/// When Omabits should raise a desktop notification and whether it chimes.
#[derive(Clone, Debug)]
pub struct NotificationConfig {
    pub enabled: bool,
    /// Notify when a scheduled habit starts.
    pub habits: bool,
    /// Notify when a calendar block starts.
    pub blocks: bool,
    pub sound: bool,
    pub sound_file: PathBuf,
}

impl Default for NotificationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            habits: true,
            blocks: true,
            sound: true,
            sound_file: PathBuf::from(DEFAULT_SOUND_FILE),
        }
    }
}

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub theme: Theme,
    pub day_start: i32,
    pub day_end: i32,
    pub week_starts_monday: bool,
    pub notifications: NotificationConfig,
    pub font_sans: Option<PathBuf>,
    pub font_sans_bold: Option<PathBuf>,
    pub font_mono: Option<PathBuf>,
    pub font_mono_bold: Option<PathBuf>,
}

impl AppConfig {
    pub fn load() -> Self {
        let file = load_file_config();
        let theme = load_theme(&file.theme);

        let day_start = file
            .general
            .day_start
            .unwrap_or(DEFAULT_DAY_START)
            .clamp(0, 22);
        let day_end = file
            .general
            .day_end
            .unwrap_or(DEFAULT_DAY_END)
            .clamp(day_start + 1, 24);

        let fonts = &file.fonts;
        let notifications = NotificationConfig {
            enabled: file.notifications.enabled.unwrap_or(true),
            habits: file.notifications.habits.unwrap_or(true),
            blocks: file.notifications.blocks.unwrap_or(true),
            sound: file.notifications.sound.unwrap_or(true),
            sound_file: file
                .notifications
                .sound_file
                .as_deref()
                .map(expand_tilde)
                .unwrap_or_else(|| PathBuf::from(DEFAULT_SOUND_FILE)),
        };
        Self {
            theme,
            day_start,
            day_end,
            week_starts_monday: file.general.week_starts_monday.unwrap_or(true),
            notifications,
            font_sans: resolve_font(
                fonts.sans.as_deref(),
                &[
                    "/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf",
                    "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
                    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
                ],
            ),
            font_sans_bold: resolve_font(
                fonts.sans_bold.as_deref(),
                &[
                    "/usr/share/fonts/Adwaita/AdwaitaSans-Bold.ttf",
                    "/usr/share/fonts/liberation/LiberationSans-Bold.ttf",
                    "/usr/share/fonts/noto/NotoSans-Bold.ttf",
                ],
            ),
            font_mono: resolve_font(
                fonts.mono.as_deref(),
                &[
                    "/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf",
                    "/usr/share/fonts/Adwaita/AdwaitaMono-Regular.ttf",
                    "/usr/share/fonts/liberation/LiberationMono-Regular.ttf",
                ],
            ),
            font_mono_bold: resolve_font(
                fonts.mono_bold.as_deref(),
                &[
                    "/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Bold.ttf",
                    "/usr/share/fonts/Adwaita/AdwaitaMono-Bold.ttf",
                    "/usr/share/fonts/liberation/LiberationMono-Bold.ttf",
                ],
            ),
        }
    }
}

pub fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_path() -> PathBuf {
    home_dir().join(".config").join(APP_DIR).join("config.toml")
}

pub fn theme_colors_path() -> Option<PathBuf> {
    [
        home_dir()
            .join(".config/omarchy/current/theme")
            .join("colors.toml"),
        home_dir()
            .join(".local/state/omarchy/current/theme")
            .join("colors.toml"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

/// A cheap change detector for live theme reloading.
pub fn appearance_stamp() -> Option<SystemTime> {
    let mut stamp = config_path()
        .metadata()
        .and_then(|meta| meta.modified())
        .ok();
    if let Some(path) = theme_colors_path()
        && let Ok(modified) = path.metadata().and_then(|meta| meta.modified())
    {
        stamp = Some(stamp.map_or(modified, |current| current.max(modified)));
    }
    stamp
}

fn load_theme(overrides: &ThemeOverrides) -> Theme {
    let mut palette = Palette::fallback();
    let mut source = "built-in fallback palette".to_owned();

    if let Some(path) = theme_colors_path()
        && let Ok(raw) = fs::read_to_string(&path)
        && let Ok(colors) = toml::from_str::<ThemeFile>(&raw)
    {
        palette.apply_colors(&colors);
        source = display_path(&path);
    }

    palette.apply_overrides(overrides);
    Theme { palette, source }
}

fn load_file_config() -> FileConfig {
    let path = config_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return FileConfig::default();
    };
    match toml::from_str::<FileConfig>(&raw) {
        Ok(config) => config,
        Err(error) => {
            eprintln!(
                "omabits: ignoring invalid config at {}: {error}",
                path.display()
            );
            FileConfig::default()
        }
    }
}

fn resolve_font(configured: Option<&str>, candidates: &[&str]) -> Option<PathBuf> {
    if let Some(configured) = configured {
        let path = expand_tilde(configured);
        if path.is_file() {
            return Some(path);
        }
        eprintln!("omabits: font not found: {}", path.display());
    }
    candidates
        .iter()
        .map(PathBuf::from)
        .find(|path| path.is_file())
}

fn expand_tilde(value: &str) -> PathBuf {
    if let Some(rest) = value.strip_prefix("~/") {
        home_dir().join(rest)
    } else if value == "~" {
        home_dir()
    } else {
        PathBuf::from(value)
    }
}

fn display_path(path: &Path) -> String {
    if let Ok(stripped) = path.strip_prefix(home_dir()) {
        format!("~/{}", stripped.display())
    } else {
        path.display().to_string()
    }
}

/// Parses `#rgb`, `#rrggbb`, and `#rrggbbaa` (with or without `#`).
pub fn parse_hex(value: &str) -> Option<Color32> {
    let hex = value.trim().trim_start_matches('#');
    match hex.len() {
        3 => {
            let mut chars = hex.chars();
            let r = chars.next()?.to_digit(16)? as u8 * 17;
            let g = chars.next()?.to_digit(16)? as u8 * 17;
            let b = chars.next()?.to_digit(16)? as u8 * 17;
            Some(Color32::from_rgb(r, g, b))
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some(Color32::from_rgb(r, g, b))
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some(Color32::from_rgba_unmultiplied(r, g, b, a))
        }
        _ => None,
    }
}

pub fn to_hex(color: Color32) -> String {
    if color.a() == 255 {
        format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
    } else {
        format!(
            "#{:02x}{:02x}{:02x}{:02x}",
            color.r(),
            color.g(),
            color.b(),
            color.a()
        )
    }
}

pub fn normalize_hex(value: &str) -> Option<String> {
    parse_hex(value).map(to_hex)
}

pub fn mix(from: Color32, to: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color32::from_rgb(
        lerp(from.r(), to.r()),
        lerp(from.g(), to.g()),
        lerp(from.b(), to.b()),
    )
}

pub fn lighten(color: Color32, amount: f32) -> Color32 {
    mix(color, Color32::WHITE, amount)
}

#[derive(Debug, Default, Deserialize)]
struct ThemeFile {
    background: Option<String>,
    dark_background: Option<String>,
    darker_background: Option<String>,
    lighter_background: Option<String>,
    foreground: Option<String>,
    dark_foreground: Option<String>,
    light_foreground: Option<String>,
    bright_foreground: Option<String>,
    accent: Option<String>,
    selection: Option<String>,
    muted: Option<String>,
    red: Option<String>,
    yellow: Option<String>,
    orange: Option<String>,
    green: Option<String>,
    cyan: Option<String>,
    blue: Option<String>,
    magenta: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct ThemeOverrides {
    background: Option<String>,
    dark_background: Option<String>,
    darker_background: Option<String>,
    lighter_background: Option<String>,
    foreground: Option<String>,
    dark_foreground: Option<String>,
    light_foreground: Option<String>,
    bright_foreground: Option<String>,
    accent: Option<String>,
    selection: Option<String>,
    muted: Option<String>,
    red: Option<String>,
    yellow: Option<String>,
    orange: Option<String>,
    green: Option<String>,
    cyan: Option<String>,
    blue: Option<String>,
    magenta: Option<String>,
    border: Option<String>,
    border_soft: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct FileConfig {
    #[serde(default)]
    theme: ThemeOverrides,
    #[serde(default)]
    general: GeneralOverrides,
    #[serde(default)]
    notifications: NotificationOverrides,
    #[serde(default)]
    fonts: FontOverrides,
}

#[derive(Debug, Default, Deserialize)]
struct GeneralOverrides {
    day_start: Option<i32>,
    day_end: Option<i32>,
    week_starts_monday: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
struct NotificationOverrides {
    enabled: Option<bool>,
    habits: Option<bool>,
    blocks: Option<bool>,
    sound: Option<bool>,
    sound_file: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct FontOverrides {
    sans: Option<String>,
    sans_bold: Option<String>,
    mono: Option<String>,
    mono_bold: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_in_three_forms() {
        assert_eq!(parse_hex("#0d1117"), Some(Color32::from_rgb(13, 17, 23)));
        assert_eq!(parse_hex("0d1117"), Some(Color32::from_rgb(13, 17, 23)));
        assert_eq!(parse_hex("#fff"), Some(Color32::WHITE));
        assert_eq!(parse_hex("nope"), None);
    }

    #[test]
    fn normalizes_hex() {
        assert_eq!(normalize_hex("fff").as_deref(), Some("#ffffff"));
        assert_eq!(normalize_hex("#39d353").as_deref(), Some("#39d353"));
        assert_eq!(normalize_hex("zzzzzz"), None);
    }

    #[test]
    fn mixes_toward_white() {
        let black = Color32::BLACK;
        assert_eq!(lighten(black, 0.5), Color32::from_rgb(128, 128, 128));
    }
}
