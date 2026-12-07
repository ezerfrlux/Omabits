//! The custom-drawn Omabits interface.
//!
//! Flat surfaces, 1px rules, tight spacing, and a hand-painted calendar give
//! the app the same language as the Omarchy desktop. Colours and fonts come
//! from [`AppConfig`] and reload live when the active theme changes.

use crate::config::{self, AppConfig, Palette};
use crate::db::{self, Database};
use crate::models::{
    Frequency, Habit, MINUTES_PER_DAY, TimeBlock, format_time, parse_time, snap_minute, week_start,
    weekday_from_iso,
};
use crate::notifications;
use chrono::{Datelike, Duration as ChronoDuration, Local, NaiveDate, Timelike, Weekday};
use eframe::egui::{
    self, Align, Align2, Color32, Context, CornerRadius, CursorIcon, FontData, FontDefinitions,
    FontFamily, FontId, Frame, Id, Key, Layout, Margin, Modifiers, Pos2, Rect, Response, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, TextEdit, TextStyle, Ui, Vec2, ViewportCommand, pos2,
    vec2,
};
use egui::style::WidgetVisuals;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

const TOP_BAR_HEIGHT: f32 = 44.0;
const STATUS_BAR_HEIGHT: f32 = 28.0;
const SIDEBAR_WIDTH: f32 = 300.0;
const HABIT_ROW_HEIGHT: f32 = 62.0;
const GUTTER_WIDTH: f32 = 48.0;
const DAY_HEADER_HEIGHT: f32 = 38.0;
const WEEK_HEADER_HEIGHT: f32 = 54.0;

const SANS: &str = "omabits-sans";
const SANS_BOLD: &str = "omabits-sans-bold";
const MONO_BOLD: &str = "omabits-mono-bold";

const HINTS: &str = "n new   e edit   d delete   space done   tab day/week   ? help";
const HINTS_NARROW: &str = "n new   space done   tab view   ? help";
const BUY_ME_A_COFFEE_URL: &str = "https://buymeacoffee.com/ezerfrlux";

// ---------------------------------------------------------------------------
// Fonts and style
// ---------------------------------------------------------------------------

pub fn install(ctx: &Context, config: &AppConfig) {
    install_fonts(ctx, config);
    apply_style(ctx, &config.theme.palette);
}

fn install_fonts(ctx: &Context, config: &AppConfig) {
    let mut fonts = FontDefinitions::default();

    if let Some(path) = config.font_sans.as_deref()
        && let Ok(bytes) = std::fs::read(path)
    {
        fonts
            .font_data
            .insert(SANS.to_owned(), Arc::new(FontData::from_owned(bytes)));
        if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
            family.insert(0, SANS.to_owned());
        }
    }
    if let Some(path) = config.font_mono.as_deref()
        && let Ok(bytes) = std::fs::read(path)
    {
        fonts.font_data.insert(
            "omabits-mono".to_owned(),
            Arc::new(FontData::from_owned(bytes)),
        );
        if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
            family.insert(0, "omabits-mono".to_owned());
        }
    }

    register_named(
        &mut fonts,
        SANS_BOLD,
        config.font_sans_bold.as_deref(),
        &FontFamily::Proportional,
    );
    register_named(
        &mut fonts,
        MONO_BOLD,
        config.font_mono_bold.as_deref(),
        &FontFamily::Monospace,
    );

    ctx.set_fonts(fonts);
}

fn register_named(
    fonts: &mut FontDefinitions,
    alias: &str,
    path: Option<&Path>,
    fallback: &FontFamily,
) {
    let mut installed = false;
    if let Some(path) = path
        && let Ok(bytes) = std::fs::read(path)
    {
        fonts
            .font_data
            .insert(alias.to_owned(), Arc::new(FontData::from_owned(bytes)));
        installed = true;
    }

    let mut list = if installed {
        vec![alias.to_owned()]
    } else {
        Vec::new()
    };
    if let Some(fallback_list) = fonts.families.get(fallback) {
        list.extend(fallback_list.iter().cloned());
    }
    fonts
        .families
        .insert(FontFamily::Name(Arc::from(alias)), list);
}

fn apply_style(ctx: &Context, p: &Palette) {
    ctx.set_theme(egui::Theme::Dark);

    let mut text_styles = BTreeMap::new();
    text_styles.insert(TextStyle::Body, sans(12.5));
    text_styles.insert(TextStyle::Button, sans(12.0));
    text_styles.insert(TextStyle::Monospace, mono(11.0));
    text_styles.insert(TextStyle::Small, mono(9.0));
    text_styles.insert(TextStyle::Heading, sans_bold(18.0));

    let mut visuals = egui::Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = Some(p.foreground);
    visuals.weak_text_color = Some(p.dark_foreground);
    visuals.panel_fill = p.background;
    visuals.window_fill = p.dark_background;
    visuals.window_stroke = Stroke::new(1.0, p.border);
    visuals.window_corner_radius = CornerRadius::ZERO;
    visuals.window_shadow = egui::Shadow::NONE;
    visuals.window_highlight_topmost = false;
    visuals.menu_corner_radius = CornerRadius::ZERO;
    visuals.popup_shadow = egui::Shadow::NONE;
    visuals.extreme_bg_color = p.darker_background;
    visuals.faint_bg_color = p.dark_background;
    visuals.text_edit_bg_color = Some(p.darker_background);
    visuals.code_bg_color = p.darker_background;
    visuals.hyperlink_color = p.blue;
    visuals.warn_fg_color = p.yellow;
    visuals.error_fg_color = p.red;
    visuals.selection.bg_fill = with_alpha(p.selection, 190);
    visuals.selection.stroke = Stroke::new(1.0, p.bright_foreground);
    visuals.text_cursor.stroke = Stroke::new(1.5, p.accent);
    visuals.text_cursor.preview = false;
    visuals.button_frame = false;
    visuals.striped = false;

    paint_widget(
        &mut visuals.widgets.noninteractive,
        p.background,
        p.background,
        p.border_soft,
        p.foreground,
    );
    paint_widget(
        &mut visuals.widgets.inactive,
        p.lighter_background,
        p.lighter_background,
        p.border,
        p.foreground,
    );
    paint_widget(
        &mut visuals.widgets.hovered,
        config::lighten(p.lighter_background, 0.04),
        config::lighten(p.lighter_background, 0.04),
        p.muted,
        p.bright_foreground,
    );
    paint_widget(
        &mut visuals.widgets.active,
        with_alpha(p.selection, 180),
        with_alpha(p.selection, 180),
        p.accent,
        p.bright_foreground,
    );
    paint_widget(
        &mut visuals.widgets.open,
        with_alpha(p.selection, 150),
        with_alpha(p.selection, 150),
        p.accent,
        p.bright_foreground,
    );

    ctx.all_styles_mut(move |style| {
        style.text_styles = text_styles.clone();
        style.visuals = visuals.clone();
        style.animation_time = 0.08;
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(8.0, 4.0);
        style.spacing.interact_size = vec2(22.0, 22.0);
        style.spacing.window_margin = Margin::ZERO;
        style.spacing.menu_margin = Margin::ZERO;
        style.spacing.scroll = egui::style::ScrollStyle::thin();
        style.spacing.scroll.floating = true;
        style.spacing.scroll.bar_width = 4.0;
    });
}

fn paint_widget(
    widget: &mut WidgetVisuals,
    bg: Color32,
    weak_bg: Color32,
    border: Color32,
    fg: Color32,
) {
    widget.bg_fill = bg;
    widget.weak_bg_fill = weak_bg;
    widget.bg_stroke = Stroke::new(1.0, border);
    widget.fg_stroke = Stroke::new(1.0, fg);
    widget.corner_radius = CornerRadius::ZERO;
    widget.expansion = 0.0;
}

fn sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

fn sans_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from(SANS_BOLD)))
}

fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn item_color(raw: &str, fallback: Color32) -> Color32 {
    config::parse_hex(raw).unwrap_or(fallback)
}

// ---------------------------------------------------------------------------
// Application state
// ---------------------------------------------------------------------------

pub struct OmabitsApp {
    db: Database,
    config: AppConfig,
    habits: Vec<Habit>,
    completions: HashMap<i64, HashSet<NaiveDate>>,
    blocks: Vec<TimeBlock>,
    today: NaiveDate,
    selected_date: NaiveDate,
    view: ViewMode,
    focus: Focus,
    selection: Option<Selection>,
    overlay: Overlay,
    drag: Option<DragState>,
    range_drag: Option<RangeDrag>,
    status: Option<StatusMessage>,
    theme_stamp: Option<SystemTime>,
    last_theme_check: Instant,
    now_minute: i32,
    user_name: Option<String>,
    /// Last `(date, minute)` pair already checked for reminders.
    last_reminder_slot: Option<(NaiveDate, i32)>,
    /// Start times already announced, so a reminder fires only once.
    fired_reminders: HashSet<ReminderKey>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ReminderKey {
    kind: ItemKind,
    id: i64,
    date: NaiveDate,
    start_minute: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Reminder {
    key: ReminderKey,
    title: String,
    body: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewMode {
    Day,
    Week,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    Habits,
    Calendar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Selection {
    Habit(i64),
    Block(i64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ItemKind {
    Habit,
    Block,
}

#[derive(Clone)]
struct CalItem {
    id: i64,
    kind: ItemKind,
    date: NaiveDate,
    title: String,
    time: String,
    start: i32,
    end: i32,
    color: Color32,
    completed: bool,
    lane: usize,
    lanes: usize,
}

struct DayLayout {
    date: NaiveDate,
    column: Rect,
    items: Vec<CalItem>,
    rects: Vec<Rect>,
}

#[derive(Clone, Copy)]
struct DragState {
    block_id: i64,
    mode: DragMode,
    grab_offset: i32,
    moved: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DragMode {
    Move,
    Resize,
}

#[derive(Clone, Copy, Debug)]
struct RangeDrag {
    date: NaiveDate,
    anchor_minute: i32,
    cursor_minute: i32,
}

impl RangeDrag {
    fn bounds(self, range: (i32, i32)) -> (i32, i32) {
        snapped_range(self.anchor_minute, self.cursor_minute, range.0, range.1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StatusKind {
    Ok,
    Error,
}

struct StatusMessage {
    text: String,
    kind: StatusKind,
    until: Instant,
}

enum Overlay {
    None,
    Welcome(Box<WelcomeForm>),
    Habit(Box<HabitForm>),
    Block(Box<BlockForm>),
    Help,
    Confirm(Confirm),
}

struct WelcomeForm {
    name: String,
    focus_name: bool,
}

struct HabitForm {
    id: Option<i64>,
    name: String,
    description: String,
    time: String,
    duration: String,
    daily: bool,
    days: [bool; 7],
    color: String,
    error: String,
    focus_name: bool,
}

struct BlockForm {
    id: Option<i64>,
    title: String,
    date: String,
    time: String,
    end_time: String,
    color: String,
    error: String,
    focus_title: bool,
}

struct Confirm {
    kind: ConfirmKind,
    title: String,
    detail: String,
}

#[derive(Clone, Copy)]
enum ConfirmKind {
    Habit(i64),
    Block(i64),
}

#[derive(Clone, Copy)]
enum Action {
    Next,
    Previous,
    PreviousDay,
    NextDay,
    PreviousWeek,
    NextWeek,
    Today,
    ToggleView,
    SwitchFocus,
    New,
    Edit,
    Delete,
    ToggleDone,
    Help,
    MoveBlockMinutes(i32),
    MoveBlockDays(i64),
}

// ---------------------------------------------------------------------------
// Core behaviour
// ---------------------------------------------------------------------------

impl OmabitsApp {
    pub fn new(db: Database, config: AppConfig) -> Self {
        let today = Local::now().date_naive();
        let stored_name = db.get_meta("user_name").ok().flatten();
        let first_run = stored_name.is_none();
        let user_name = stored_name
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());

        let mut app = Self {
            db,
            config,
            habits: Vec::new(),
            completions: HashMap::new(),
            blocks: Vec::new(),
            today,
            selected_date: today,
            view: ViewMode::Day,
            focus: Focus::Habits,
            selection: None,
            overlay: if first_run {
                Overlay::Welcome(Box::new(WelcomeForm {
                    name: String::new(),
                    focus_name: true,
                }))
            } else {
                Overlay::None
            },
            drag: None,
            range_drag: None,
            status: None,
            theme_stamp: config::appearance_stamp(),
            last_theme_check: Instant::now(),
            now_minute: {
                let now = Local::now();
                now.hour() as i32 * 60 + now.minute() as i32
            },
            user_name,
            last_reminder_slot: None,
            fired_reminders: HashSet::new(),
        };
        app.reload_all();
        if std::env::var_os("OMABITS_DEBUG_HABIT").is_some() {
            app.open_habit_editor(None);
            if let Overlay::Habit(form) = &mut app.overlay {
                form.daily = false;
                form.focus_name = false;
            }
        }
        app
    }

    fn reload_all(&mut self) {
        self.reload_habits();
        self.reload_completions();
        self.reload_blocks();
    }

    fn reload_habits(&mut self) {
        match self.db.list_habits() {
            Ok(habits) => {
                self.habits = habits;
                if let Some(Selection::Habit(id)) = self.selection
                    && !self.habits.iter().any(|habit| habit.id == id)
                {
                    self.selection = None;
                }
            }
            Err(error) => self.set_error(format!("Could not load habits: {error}")),
        }
    }

    fn reload_completions(&mut self) {
        match self.db.all_completions() {
            Ok(completions) => self.completions = completions,
            Err(error) => self.set_error(format!("Could not load completions: {error}")),
        }
    }

    fn reload_blocks(&mut self) {
        match self.db.list_blocks() {
            Ok(blocks) => {
                self.blocks = blocks;
                if let Some(Selection::Block(id)) = self.selection
                    && !self.blocks.iter().any(|block| block.id == id)
                {
                    self.selection = None;
                }
            }
            Err(error) => self.set_error(format!("Could not load blocks: {error}")),
        }
    }

    fn tick(&mut self, ctx: &Context) {
        let now = Local::now();
        self.today = now.date_naive();
        self.now_minute = now.hour() as i32 * 60 + now.minute() as i32;
        self.process_reminders(self.today, self.now_minute);

        if self.last_theme_check.elapsed() >= Duration::from_secs(1) {
            self.last_theme_check = Instant::now();
            let stamp = config::appearance_stamp();
            if stamp != self.theme_stamp {
                self.theme_stamp = stamp;
                self.config = AppConfig::load();
                install(ctx, &self.config);
                self.set_ok("theme reloaded");
            }
        }

        if self
            .status
            .as_ref()
            .is_some_and(|status| Instant::now() >= status.until)
        {
            self.status = None;
        }

        // Wake up promptly while a transient status message is visible so it
        // clears on time. Otherwise wake at the next minute boundary so a
        // start-time reminder lands on time even when the window is idle.
        let repaint = if self.status.is_some() {
            Duration::from_millis(250)
        } else {
            Duration::from_secs(60 - u64::from(now.second()).min(59))
        };
        ctx.request_repaint_after(repaint);
    }

    /// Returns `true` the first time a new `(date, minute)` pair is seen.
    fn reminder_slot_changed(&mut self, date: NaiveDate, minute: i32) -> bool {
        match self.last_reminder_slot {
            None => {
                // Do not announce everything that started before launch.
                self.last_reminder_slot = Some((date, minute));
                false
            }
            Some((last_date, last_minute)) if last_date == date && last_minute == minute => false,
            Some((last_date, _)) => {
                if last_date != date {
                    self.fired_reminders.clear();
                }
                self.last_reminder_slot = Some((date, minute));
                true
            }
        }
    }

    /// Bumps the clock and raises notifications for anything starting now.
    fn process_reminders(&mut self, date: NaiveDate, minute: i32) {
        if !self.reminder_slot_changed(date, minute) {
            return;
        }
        if !self.config.notifications.enabled {
            return;
        }

        for reminder in self.reminders_at(date, minute) {
            if !self.fired_reminders.insert(reminder.key) {
                continue;
            }
            notifications::notify(&reminder.title, &reminder.body);
            if self.config.notifications.sound {
                notifications::play_sound(&self.config.notifications.sound_file);
            }
        }
    }

    /// Habits and blocks that start at `minute` on `date`.
    fn reminders_at(&self, date: NaiveDate, minute: i32) -> Vec<Reminder> {
        let mut reminders = Vec::new();

        if self.config.notifications.habits {
            for habit in &self.habits {
                if habit.start_minute != minute
                    || !habit.frequency.is_due(date)
                    || date < habit.created_date(self.today)
                    || self
                        .completions
                        .get(&habit.id)
                        .is_some_and(|set| set.contains(&date))
                {
                    continue;
                }
                reminders.push(Reminder {
                    key: ReminderKey {
                        kind: ItemKind::Habit,
                        id: habit.id,
                        date,
                        start_minute: habit.start_minute,
                    },
                    title: habit.name.clone(),
                    body: format!("Habit starting now · {}", habit.time_range()),
                });
            }
        }

        if self.config.notifications.blocks {
            for block in &self.blocks {
                if block.date != date || block.start_minute != minute {
                    continue;
                }
                reminders.push(Reminder {
                    key: ReminderKey {
                        kind: ItemKind::Block,
                        id: block.id,
                        date,
                        start_minute: block.start_minute,
                    },
                    title: block.title.clone(),
                    body: format!("Block starting now · {}", block.time_range()),
                });
            }
        }

        reminders.sort_by(|a, b| a.title.cmp(&b.title));
        reminders
    }

    fn set_ok(&mut self, text: impl Into<String>) {
        self.status = Some(StatusMessage {
            text: text.into(),
            kind: StatusKind::Ok,
            until: Instant::now() + Duration::from_millis(2400),
        });
    }

    fn set_error(&mut self, text: impl Into<String>) {
        self.status = Some(StatusMessage {
            text: text.into(),
            kind: StatusKind::Error,
            until: Instant::now() + Duration::from_millis(4200),
        });
    }

    fn range(&self) -> (i32, i32) {
        (self.config.day_start * 60, self.config.day_end * 60)
    }

    fn visible_dates(&self) -> Vec<NaiveDate> {
        match self.view {
            ViewMode::Day => vec![self.selected_date],
            ViewMode::Week => {
                let start = week_start(self.selected_date, self.config.week_starts_monday);
                (0..7)
                    .map(|offset| start + ChronoDuration::days(offset))
                    .collect()
            }
        }
    }

    fn day_stats(&self, date: NaiveDate) -> (usize, usize, usize) {
        let mut due = 0;
        let mut done = 0;
        for habit in &self.habits {
            if habit.frequency.is_due(date) && date >= habit.created_date(self.today) {
                due += 1;
                if self
                    .completions
                    .get(&habit.id)
                    .is_some_and(|set| set.contains(&date))
                {
                    done += 1;
                }
            }
        }
        let blocks = self
            .blocks
            .iter()
            .filter(|block| block.date == date)
            .count();
        (due, done, blocks)
    }

    fn period_contains_today(&self) -> bool {
        self.visible_dates().contains(&self.today)
    }

    fn period_label(&self) -> (String, String) {
        match self.view {
            ViewMode::Day => {
                let weekday = weekday_long(self.selected_date).to_uppercase();
                let kicker = if self.selected_date == self.today {
                    format!("TODAY · {weekday}")
                } else {
                    weekday
                };
                (kicker, self.selected_date.format("%d %B %Y").to_string())
            }
            ViewMode::Week => {
                let start = week_start(self.selected_date, self.config.week_starts_monday);
                let end = start + ChronoDuration::days(6);
                (
                    format!("WEEK {:02}", start.iso_week().week()),
                    format_week_range(start, end),
                )
            }
        }
    }

    fn items_for(&self, date: NaiveDate) -> Vec<CalItem> {
        let palette = self.config.theme.palette;
        let mut items = Vec::new();

        for habit in &self.habits {
            if !habit.frequency.is_due(date) || date < habit.created_date(self.today) {
                continue;
            }
            items.push(CalItem {
                id: habit.id,
                kind: ItemKind::Habit,
                date,
                title: habit.name.clone(),
                time: habit.time_range(),
                start: habit.start_minute.clamp(0, 1439),
                end: habit.end_minute(),
                color: item_color(&habit.color, palette.accent),
                completed: self
                    .completions
                    .get(&habit.id)
                    .is_some_and(|set| set.contains(&date)),
                lane: 0,
                lanes: 1,
            });
        }

        for block in &self.blocks {
            if block.date != date {
                continue;
            }
            items.push(CalItem {
                id: block.id,
                kind: ItemKind::Block,
                date,
                title: block.title.clone(),
                time: block.time_range(),
                start: block.start_minute.clamp(0, 1439),
                end: block.end_minute(),
                color: item_color(&block.color, palette.blue),
                completed: false,
                lane: 0,
                lanes: 1,
            });
        }

        items.sort_by_key(|item| (item.start, item.end, item.kind == ItemKind::Block));
        items
    }

    fn suggested_slot(&self) -> (NaiveDate, i32, i32) {
        let (range_start, range_end) = self.range();
        let mut start = if self.selected_date == self.today {
            snap_minute(self.now_minute.max(range_start), 15)
        } else {
            range_start + 3 * 60
        };
        let max_start = (range_end - 60).max(range_start);
        start = start.clamp(range_start, max_start);
        (self.selected_date, start, 60.min(range_end - start).max(15))
    }

    // -- keyboard ----------------------------------------------------------

    fn handle_shortcuts(&mut self, ctx: &Context) {
        if !matches!(&self.overlay, Overlay::None) {
            return;
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }

        let mut action = None;
        ctx.input_mut(|input| {
            macro_rules! press {
                ($modifiers:expr, $key:expr, $value:expr) => {
                    if action.is_none() && input.consume_key($modifiers, $key) {
                        action = Some($value);
                    }
                };
            }

            press!(Modifiers::SHIFT, Key::Tab, Action::SwitchFocus);
            press!(Modifiers::SHIFT, Key::J, Action::MoveBlockMinutes(15));
            press!(Modifiers::SHIFT, Key::K, Action::MoveBlockMinutes(-15));
            press!(Modifiers::SHIFT, Key::H, Action::MoveBlockDays(-1));
            press!(Modifiers::SHIFT, Key::L, Action::MoveBlockDays(1));
            press!(Modifiers::NONE, Key::Questionmark, Action::Help);
            press!(Modifiers::NONE, Key::Tab, Action::ToggleView);

            press!(Modifiers::NONE, Key::J, Action::Next);
            press!(Modifiers::NONE, Key::ArrowDown, Action::Next);
            press!(Modifiers::NONE, Key::K, Action::Previous);
            press!(Modifiers::NONE, Key::ArrowUp, Action::Previous);

            press!(Modifiers::NONE, Key::H, Action::PreviousDay);
            press!(Modifiers::NONE, Key::ArrowLeft, Action::PreviousDay);
            press!(Modifiers::NONE, Key::L, Action::NextDay);
            press!(Modifiers::NONE, Key::ArrowRight, Action::NextDay);

            press!(Modifiers::NONE, Key::PageUp, Action::PreviousWeek);
            press!(Modifiers::NONE, Key::PageDown, Action::NextWeek);
            press!(Modifiers::NONE, Key::T, Action::Today);
            press!(Modifiers::NONE, Key::Home, Action::Today);
            press!(Modifiers::NONE, Key::N, Action::New);
            press!(Modifiers::NONE, Key::E, Action::Edit);
            press!(Modifiers::NONE, Key::Enter, Action::Edit);
            press!(Modifiers::NONE, Key::D, Action::Delete);
            press!(Modifiers::NONE, Key::Space, Action::ToggleDone);
        });

        if let Some(action) = action {
            self.apply_action(action);
        }
    }

    fn apply_action(&mut self, action: Action) {
        match action {
            Action::Next => self.select_neighbor(1),
            Action::Previous => self.select_neighbor(-1),
            Action::PreviousDay => self.step_days(-1),
            Action::NextDay => self.step_days(1),
            Action::PreviousWeek => self.step_days(-7),
            Action::NextWeek => self.step_days(7),
            Action::Today => {
                self.selected_date = self.today;
            }
            Action::ToggleView => {
                self.view = match self.view {
                    ViewMode::Day => ViewMode::Week,
                    ViewMode::Week => ViewMode::Day,
                };
            }
            Action::SwitchFocus => {
                self.focus = match self.focus {
                    Focus::Habits => Focus::Calendar,
                    Focus::Calendar => Focus::Habits,
                };
            }
            Action::New => self.new_for_focus(),
            Action::Edit => self.edit_selection(),
            Action::Delete => self.confirm_selection(),
            Action::ToggleDone => self.toggle_selected_completion(),
            Action::Help => self.overlay = Overlay::Help,
            Action::MoveBlockMinutes(minutes) => self.nudge_block(Some(minutes), 0),
            Action::MoveBlockDays(days) => self.nudge_block(None, days),
        }
    }

    fn step_days(&mut self, days: i64) {
        self.selected_date += ChronoDuration::days(days);
        self.focus = Focus::Calendar;
    }

    fn select_neighbor(&mut self, direction: i32) {
        match self.focus {
            Focus::Habits => {
                if self.habits.is_empty() {
                    return;
                }
                let current = match self.selection {
                    Some(Selection::Habit(id)) => {
                        self.habits.iter().position(|habit| habit.id == id)
                    }
                    _ => None,
                };
                let next = match current {
                    Some(index) => {
                        (index as i32 + direction).rem_euclid(self.habits.len() as i32) as usize
                    }
                    None if direction >= 0 => 0,
                    None => self.habits.len() - 1,
                };
                self.selection = Some(Selection::Habit(self.habits[next].id));
            }
            Focus::Calendar => {
                let mut entries: Vec<(NaiveDate, Selection)> = Vec::new();
                for date in self.visible_dates() {
                    for item in self.items_for(date) {
                        let selection = match item.kind {
                            ItemKind::Habit => Selection::Habit(item.id),
                            ItemKind::Block => Selection::Block(item.id),
                        };
                        entries.push((date, selection));
                    }
                }
                if entries.is_empty() {
                    self.set_ok("nothing scheduled in this view");
                    return;
                }
                let current = self
                    .selection
                    .and_then(|selection| entries.iter().position(|(_, item)| *item == selection));
                let next = match current {
                    Some(index) => {
                        (index as i32 + direction).rem_euclid(entries.len() as i32) as usize
                    }
                    None if direction >= 0 => 0,
                    None => entries.len() - 1,
                };
                let (date, selection) = entries[next];
                self.selected_date = date;
                self.selection = Some(selection);
            }
        }
    }

    fn new_for_focus(&mut self) {
        match self.focus {
            Focus::Habits => self.open_habit_editor(None),
            Focus::Calendar => {
                let slot = self.suggested_slot();
                self.open_block_editor(None, Some(slot));
            }
        }
    }

    fn edit_selection(&mut self) {
        match self.selection {
            Some(Selection::Habit(id)) => self.open_habit_editor(Some(id)),
            Some(Selection::Block(id)) => self.open_block_editor(Some(id), None),
            None => self.set_error("nothing selected"),
        }
    }

    fn confirm_selection(&mut self) {
        match self.selection {
            Some(Selection::Habit(id)) => {
                let name = self
                    .habits
                    .iter()
                    .find(|habit| habit.id == id)
                    .map(|habit| habit.name.clone())
                    .unwrap_or_else(|| "this habit".to_owned());
                self.overlay = Overlay::Confirm(Confirm {
                    kind: ConfirmKind::Habit(id),
                    title: format!("Delete “{name}”?"),
                    detail:
                        "Its completion history will be removed as well. This cannot be undone."
                            .to_owned(),
                });
            }
            Some(Selection::Block(id)) => {
                let title = self
                    .blocks
                    .iter()
                    .find(|block| block.id == id)
                    .map(|block| block.title.clone())
                    .unwrap_or_else(|| "this block".to_owned());
                self.overlay = Overlay::Confirm(Confirm {
                    kind: ConfirmKind::Block(id),
                    title: format!("Delete “{title}”?"),
                    detail: "The calendar block will be removed. This cannot be undone.".to_owned(),
                });
            }
            None => self.set_error("nothing selected"),
        }
    }

    fn toggle_selected_completion(&mut self) {
        let Some(Selection::Habit(id)) = self.selection else {
            self.set_error("select a habit first");
            return;
        };
        self.toggle_completion(id, self.selected_date);
    }

    fn toggle_completion(&mut self, habit_id: i64, date: NaiveDate) {
        match self.db.toggle_completion(habit_id, date) {
            Ok(true) => {
                self.completions.entry(habit_id).or_default().insert(date);
                self.set_ok(format!("{} marked complete", date.format("%a %d %b")));
            }
            Ok(false) => {
                if let Some(set) = self.completions.get_mut(&habit_id) {
                    set.remove(&date);
                }
                self.set_ok(format!("{} marked incomplete", date.format("%a %d %b")));
            }
            Err(error) => self.set_error(format!("Could not update completion: {error}")),
        }
    }

    fn selected_block_id(&self) -> Option<i64> {
        match self.selection {
            Some(Selection::Block(id)) => Some(id),
            _ => self.drag.map(|drag| drag.block_id),
        }
    }

    fn nudge_block(&mut self, minutes: Option<i32>, days: i64) {
        let Some(id) = self.selected_block_id() else {
            self.set_error("select a calendar block first");
            return;
        };
        let (range_start, range_end) = self.range();
        let updated = {
            let Some(block) = self.blocks.iter_mut().find(|block| block.id == id) else {
                return;
            };
            if let Some(minutes) = minutes {
                let max_start = (range_end - block.duration_minutes).max(range_start);
                block.start_minute = (block.start_minute + minutes).clamp(range_start, max_start);
            }
            if days != 0 {
                block.date += ChronoDuration::days(days);
            }
            block.clone()
        };

        match self.db.update_block(&updated) {
            Ok(()) => {
                self.selection = Some(Selection::Block(id));
                self.selected_date = updated.date;
                self.focus = Focus::Calendar;
                self.set_ok(if days != 0 {
                    "block moved to another day"
                } else {
                    "block moved"
                });
            }
            Err(error) => {
                self.set_error(format!("Could not move block: {error}"));
                self.reload_blocks();
            }
        }
    }

    // -- editors -----------------------------------------------------------

    fn open_habit_editor(&mut self, id: Option<i64>) {
        let palette = self.config.theme.palette;
        let form = match id.and_then(|id| self.habits.iter().find(|habit| habit.id == id)) {
            Some(habit) => habit_form_from(habit),
            None => default_habit_form(palette),
        };
        self.overlay = Overlay::Habit(Box::new(form));
    }

    fn open_block_editor(&mut self, id: Option<i64>, at: Option<(NaiveDate, i32, i32)>) {
        let palette = self.config.theme.palette;
        let form = if let Some(id) = id {
            match self.blocks.iter().find(|block| block.id == id) {
                Some(block) => block_form_from(block),
                None => {
                    let slot = self.suggested_slot();
                    default_block_form(palette, slot.0, slot.1, slot.2)
                }
            }
        } else if let Some((date, start, duration)) = at {
            default_block_form(palette, date, start, duration)
        } else {
            let slot = self.suggested_slot();
            default_block_form(palette, slot.0, slot.1, slot.2)
        };
        self.overlay = Overlay::Block(Box::new(form));
    }
}

fn weekday_long(date: NaiveDate) -> String {
    date.format("%A").to_string()
}

fn format_week_range(start: NaiveDate, end: NaiveDate) -> String {
    if start.year() == end.year() {
        if start.format("%b").to_string() == end.format("%b").to_string() {
            format!(
                "{} – {} {} {}",
                start.format("%d"),
                end.format("%d"),
                end.format("%B"),
                end.year()
            )
        } else {
            format!(
                "{} {} – {} {} {}",
                start.format("%d"),
                start.format("%b"),
                end.format("%d"),
                end.format("%b"),
                end.year()
            )
        }
    } else {
        format!(
            "{} {} {} – {} {} {}",
            start.format("%d"),
            start.format("%b"),
            start.year(),
            end.format("%d"),
            end.format("%b"),
            end.year()
        )
    }
}

fn default_habit_form(palette: Palette) -> HabitForm {
    HabitForm {
        id: None,
        name: String::new(),
        description: String::new(),
        time: "09:00".to_owned(),
        duration: "60".to_owned(),
        daily: true,
        days: [true; 7],
        color: config::to_hex(palette.accent),
        error: String::new(),
        focus_name: true,
    }
}

fn habit_form_from(habit: &Habit) -> HabitForm {
    let mut days = [false; 7];
    match &habit.frequency {
        Frequency::Daily => days = [true; 7],
        Frequency::Weekdays(values) => {
            for day in values {
                days[day.num_days_from_monday() as usize] = true;
            }
        }
    }
    HabitForm {
        id: Some(habit.id),
        name: habit.name.clone(),
        description: habit.description.clone(),
        time: format_time(habit.start_minute),
        duration: habit.duration_minutes.to_string(),
        daily: matches!(&habit.frequency, Frequency::Daily),
        days,
        color: habit.color.clone(),
        error: String::new(),
        focus_name: false,
    }
}

fn default_block_form(palette: Palette, date: NaiveDate, start: i32, duration: i32) -> BlockForm {
    let start = start.clamp(0, MINUTES_PER_DAY - 15);
    let end = (start + duration.max(15)).min(MINUTES_PER_DAY);
    BlockForm {
        id: None,
        title: String::new(),
        date: date.format("%Y-%m-%d").to_string(),
        time: format_time(start),
        end_time: format_block_end(end),
        color: config::to_hex(palette.blue),
        error: String::new(),
        focus_title: true,
    }
}

fn block_form_from(block: &TimeBlock) -> BlockForm {
    BlockForm {
        id: Some(block.id),
        title: block.title.clone(),
        date: block.date.format("%Y-%m-%d").to_string(),
        time: format_time(block.start_minute),
        end_time: format_block_end(block.end_minute()),
        color: block.color.clone(),
        error: String::new(),
        focus_title: false,
    }
}

fn format_block_end(minute: i32) -> String {
    if minute >= MINUTES_PER_DAY {
        "24:00".to_owned()
    } else {
        format_time(minute)
    }
}

fn parse_block_end(value: &str) -> Option<i32> {
    let value = value.trim();
    if matches!(value, "24:00" | "24.00" | "2400") {
        Some(MINUTES_PER_DAY)
    } else {
        parse_time(value)
    }
}

// ---------------------------------------------------------------------------
// Chrome: title bar, status bar, habit rail
// ---------------------------------------------------------------------------

impl OmabitsApp {
    fn top_bar(&mut self, ui: &mut Ui) {
        let p = self.config.theme.palette;
        let rect = ui.max_rect();
        let cy = rect.center().y;

        {
            let painter = ui.painter();
            painter.rect_filled(rect, CornerRadius::ZERO, p.dark_background);
            painter.hline(
                rect.x_range(),
                rect.bottom() - 0.5,
                Stroke::new(1.0, p.border),
            );
            painter.rect_filled(
                Rect::from_center_size(pos2(rect.left() + 20.0, cy), Vec2::splat(8.0)),
                CornerRadius::ZERO,
                p.accent,
            );
            painter.text(
                pos2(rect.left() + 32.0, cy),
                Align2::LEFT_CENTER,
                "omabits",
                sans_bold(14.0),
                p.bright_foreground,
            );
        }

        let drag_rect = Rect::from_min_max(rect.min, pos2(rect.left() + 128.0, rect.bottom()));
        let drag = ui
            .interact(drag_rect, Id::unique("title-drag"), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Grab);
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }

        let mut right = rect.right() - 10.0;
        let close_rect = Rect::from_min_size(pos2(right - 24.0, cy - 12.0), vec2(24.0, 24.0));
        right -= 28.0;
        let min_rect = Rect::from_min_size(pos2(right - 24.0, cy - 12.0), vec2(24.0, 24.0));
        right -= 32.0;
        let help_rect = Rect::from_min_size(pos2(right - 24.0, cy - 12.0), vec2(24.0, 24.0));
        right -= 28.0;
        let coffee_rect = Rect::from_min_size(pos2(right - 24.0, cy - 12.0), vec2(24.0, 24.0));
        right -= 32.0;
        let week_rect = Rect::from_min_size(pos2(right - 46.0, cy - 12.0), vec2(46.0, 24.0));
        let day_rect = Rect::from_min_size(pos2(right - 88.0, cy - 12.0), vec2(42.0, 24.0));

        // Keep the date block clear of the window controls. In narrow tiled
        // windows the Today button is dropped (the `t` shortcut still works)
        // and the next arrow moves beside the previous one.
        let compact = day_rect.left() - rect.left() < 540.0;
        let prev_rect = Rect::from_min_size(pos2(rect.left() + 128.0, cy - 12.0), vec2(24.0, 24.0));
        let (next_rect, date_x, today_rect) = if compact {
            (
                Rect::from_min_size(pos2(rect.left() + 156.0, cy - 12.0), vec2(24.0, 24.0)),
                rect.left() + 188.0,
                None,
            )
        } else {
            (
                Rect::from_min_size(pos2(rect.left() + 404.0, cy - 12.0), vec2(24.0, 24.0)),
                rect.left() + 158.0,
                Some(Rect::from_min_size(
                    pos2(rect.left() + 436.0, cy - 12.0),
                    vec2(58.0, 24.0),
                )),
            )
        };
        let date_width = if compact {
            (day_rect.left() - 14.0 - date_x).max(60.0)
        } else {
            238.0f32.min(day_rect.left() - 14.0 - date_x).max(60.0)
        };

        let (kicker, title) = self.period_label();
        {
            let painter = ui.painter();
            let clip =
                Rect::from_min_size(pos2(date_x, rect.top()), vec2(date_width, rect.height()));
            let painter = painter.with_clip_rect(clip);
            painter.text(
                pos2(date_x, rect.top() + 12.0),
                Align2::LEFT_CENTER,
                kicker,
                mono(8.5),
                if self.period_contains_today() {
                    p.accent
                } else {
                    p.muted
                },
            );
            painter.text(
                pos2(date_x, rect.top() + 29.0),
                Align2::LEFT_CENTER,
                title,
                sans_bold(13.5),
                p.bright_foreground,
            );
        }

        if flat_icon_button(
            ui,
            prev_rect,
            "‹",
            sans(17.0),
            p,
            Id::unique("top-previous"),
            false,
        )
        .clicked()
        {
            let step = if self.view == ViewMode::Day { 1 } else { 7 };
            self.step_days(-step);
        }
        if flat_icon_button(
            ui,
            next_rect,
            "›",
            sans(17.0),
            p,
            Id::unique("top-next"),
            false,
        )
        .clicked()
        {
            let step = if self.view == ViewMode::Day { 1 } else { 7 };
            self.step_days(step);
        }
        if let Some(today_rect) = today_rect
            && flat_label_button(
                ui,
                today_rect,
                "TODAY",
                mono(9.0),
                p,
                self.period_contains_today(),
                Id::unique("top-today"),
            )
            .clicked()
        {
            self.selected_date = self.today;
        }

        {
            let painter = ui.painter();
            painter.vline(
                day_rect.left() - 10.0,
                (cy - 10.0)..=(cy + 10.0),
                Stroke::new(1.0, p.border_soft),
            );
            painter.vline(
                min_rect.left() - 4.0,
                (cy - 10.0)..=(cy + 10.0),
                Stroke::new(1.0, p.border_soft),
            );
            let group = Rect::from_min_max(day_rect.min, week_rect.max);
            painter.rect_stroke(
                group,
                CornerRadius::ZERO,
                Stroke::new(1.0, p.border),
                StrokeKind::Inside,
            );
            painter.vline(
                day_rect.right(),
                (group.top() + 1.0)..=(group.bottom() - 1.0),
                Stroke::new(1.0, p.border),
            );
        }

        let day = flat_label_button(
            ui,
            day_rect,
            "DAY",
            mono(9.0),
            p,
            self.view == ViewMode::Day,
            Id::unique("view-day"),
        );
        let week = flat_label_button(
            ui,
            week_rect,
            "WEEK",
            mono(9.0),
            p,
            self.view == ViewMode::Week,
            Id::unique("view-week"),
        );
        if day.clicked() {
            self.view = ViewMode::Day;
        }
        if week.clicked() {
            self.view = ViewMode::Week;
        }

        if flat_icon_button(
            ui,
            coffee_rect,
            "♥",
            mono(11.0),
            p,
            Id::unique("top-coffee"),
            false,
        )
        .on_hover_text("Buy Me a Coffee")
        .clicked()
        {
            self.overlay = Overlay::Help;
        }
        if flat_icon_button(
            ui,
            help_rect,
            "?",
            mono(11.0),
            p,
            Id::unique("top-help"),
            false,
        )
        .clicked()
        {
            self.overlay = Overlay::Help;
        }
        if flat_icon_button(
            ui,
            min_rect,
            "−",
            sans(13.0),
            p,
            Id::unique("top-min"),
            false,
        )
        .clicked()
        {
            ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        if flat_icon_button(
            ui,
            close_rect,
            "×",
            sans(14.0),
            p,
            Id::unique("top-close"),
            true,
        )
        .clicked()
        {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        let p = self.config.theme.palette;
        let rect = ui.max_rect();
        let cy = rect.center().y;
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::ZERO, p.darker_background);
        painter.hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, p.border));

        painter.circle_filled(
            pos2(rect.left() + 18.0, cy),
            2.4,
            match self.focus {
                Focus::Habits => p.accent,
                Focus::Calendar => p.blue,
            },
        );
        painter.text(
            pos2(rect.left() + 28.0, cy),
            Align2::LEFT_CENTER,
            match self.focus {
                Focus::Habits => "HABITS",
                Focus::Calendar => "CALENDAR",
            },
            mono(8.5),
            p.dark_foreground,
        );

        let context = match self.selection {
            Some(Selection::Habit(id)) => self
                .habits
                .iter()
                .find(|habit| habit.id == id)
                .map(|habit| habit.name.clone())
                .unwrap_or_else(|| "nothing selected".to_owned()),
            Some(Selection::Block(id)) => self
                .blocks
                .iter()
                .find(|block| block.id == id)
                .map(|block| block.title.clone())
                .unwrap_or_else(|| "nothing selected".to_owned()),
            None => {
                let (due, done, blocks) = self.day_stats(self.selected_date);
                format!(
                    "{} · {done}/{due} done · {blocks} blocks",
                    self.selected_date.format("%a %d %b")
                )
            }
        };

        let hints = if rect.width() >= 1060.0 {
            HINTS
        } else {
            HINTS_NARROW
        };
        let hints_left = rect.right() - 16.0 - 390.0;
        let context_rect = Rect::from_min_max(
            pos2(rect.left() + 96.0, rect.top()),
            pos2((hints_left - 18.0).max(rect.left() + 120.0), rect.bottom()),
        );
        painter.with_clip_rect(context_rect).text(
            pos2(rect.left() + 96.0, cy),
            Align2::LEFT_CENTER,
            context,
            mono(9.0),
            p.foreground,
        );

        if let Some(status) = &self.status {
            let color = match status.kind {
                StatusKind::Ok => p.accent,
                StatusKind::Error => p.red,
            };
            painter.text(
                pos2(rect.right() - 16.0, cy),
                Align2::RIGHT_CENTER,
                format!(
                    "{} {}",
                    if status.kind == StatusKind::Ok {
                        "✓"
                    } else {
                        "!"
                    },
                    status.text
                ),
                mono(9.0),
                color,
            );
        } else {
            painter.text(
                pos2(rect.right() - 16.0, cy),
                Align2::RIGHT_CENTER,
                hints,
                mono(8.5),
                p.muted,
            );
        }
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let p = self.config.theme.palette;
        let rect = ui.max_rect();
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, p.dark_background);
        ui.painter().vline(
            rect.right() - 0.5,
            rect.y_range(),
            Stroke::new(1.0, p.border),
        );

        let width = ui.available_width();
        let (header_rect, _) = ui.allocate_exact_size(vec2(width, 46.0), Sense::hover());
        let (due, done, _) = self.day_stats(self.selected_date);
        {
            let painter = ui.painter();
            painter.hline(
                header_rect.x_range(),
                header_rect.bottom() - 0.5,
                Stroke::new(1.0, p.border_soft),
            );
            let title_clip = Rect::from_min_max(
                header_rect.min,
                pos2(header_rect.right() - 64.0, header_rect.bottom()),
            );
            let header_label = match &self.user_name {
                Some(name) => format!("{} · HABITS", name.to_uppercase()),
                None => "HABITS".to_owned(),
            };
            painter.with_clip_rect(title_clip).text(
                pos2(header_rect.left() + 16.0, header_rect.top() + 14.0),
                Align2::LEFT_CENTER,
                header_label,
                mono(9.5),
                p.accent,
            );
            painter.text(
                pos2(header_rect.right() - 42.0, header_rect.top() + 14.0),
                Align2::RIGHT_CENTER,
                format!("{:02}", self.habits.len()),
                mono(9.0),
                p.muted,
            );
            painter.text(
                pos2(header_rect.left() + 16.0, header_rect.top() + 31.0),
                Align2::LEFT_CENTER,
                self.selected_date
                    .format("%a %d %b")
                    .to_string()
                    .to_uppercase(),
                mono(8.5),
                p.dark_foreground,
            );
            painter.text(
                pos2(header_rect.right() - 16.0, header_rect.top() + 31.0),
                Align2::RIGHT_CENTER,
                format!("{done}/{due}"),
                mono(8.5),
                if due > 0 && done == due {
                    p.accent
                } else {
                    p.muted
                },
            );
        }

        let plus_rect = Rect::from_min_size(
            pos2(header_rect.right() - 32.0, header_rect.top() + 5.0),
            vec2(20.0, 20.0),
        );
        if flat_icon_button(
            ui,
            plus_rect,
            "+",
            mono(13.0),
            p,
            Id::unique("sidebar-new"),
            false,
        )
        .clicked()
        {
            self.open_habit_editor(None);
        }

        ScrollArea::vertical()
            .id_salt("habit-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                if self.habits.is_empty() {
                    let (empty_rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 160.0), Sense::hover());
                    let center = empty_rect.center();
                    let painter = ui.painter();
                    painter.text(
                        center,
                        Align2::CENTER_CENTER,
                        "No habits yet",
                        sans_bold(13.0),
                        p.dark_foreground,
                    );
                    painter.text(
                        center + vec2(0.0, 20.0),
                        Align2::CENTER_CENTER,
                        "Press n to create one",
                        mono(9.0),
                        p.muted,
                    );
                } else {
                    for index in 0..self.habits.len() {
                        self.habit_row(ui, index);
                    }
                    ui.add_space(12.0);
                }
            });
    }

    fn habit_row(&mut self, ui: &mut Ui, index: usize) {
        let Some(habit) = self.habits.get(index).cloned() else {
            return;
        };
        let p = self.config.theme.palette;
        let width = ui.available_width();
        let (rect, response) =
            ui.allocate_exact_size(vec2(width, HABIT_ROW_HEIGHT), Sense::click());
        let response = response.on_hover_cursor(CursorIcon::PointingHand);

        let selected = self.selection == Some(Selection::Habit(habit.id));
        let completed = self
            .completions
            .get(&habit.id)
            .is_some_and(|set| set.contains(&self.selected_date));
        let accent = item_color(&habit.color, p.accent);

        {
            let painter = ui.painter();
            if selected {
                painter.rect_filled(rect, CornerRadius::ZERO, with_alpha(p.selection, 95));
                painter.rect_filled(
                    Rect::from_min_size(rect.min, vec2(2.0, rect.height())),
                    CornerRadius::ZERO,
                    accent,
                );
            } else if response.hovered() {
                painter.rect_filled(
                    rect,
                    CornerRadius::ZERO,
                    with_alpha(p.lighter_background, 150),
                );
            }
        }

        let check = Rect::from_center_size(
            pos2(rect.right() - 22.0, rect.top() + 19.0),
            Vec2::splat(13.0),
        );
        paint_checkbox(ui, check, completed, accent, p);

        {
            let clip = Rect::from_min_max(
                pos2(rect.left() + 14.0, rect.top()),
                pos2(rect.right() - 42.0, rect.bottom()),
            );
            let painter = ui.painter().with_clip_rect(clip);
            painter.text(
                pos2(rect.left() + 14.0, rect.top() + 18.0),
                Align2::LEFT_CENTER,
                &habit.name,
                sans_bold(12.5),
                if completed {
                    p.dark_foreground
                } else {
                    p.bright_foreground
                },
            );
            painter.text(
                pos2(rect.left() + 14.0, rect.top() + 36.0),
                Align2::LEFT_CENTER,
                format!("{} · {}", habit.frequency.summary(), habit.time_range()),
                mono(8.5),
                p.dark_foreground,
            );

            let empty = HashSet::new();
            let set = self.completions.get(&habit.id).unwrap_or(&empty);
            let (current, longest) = habit.streaks(set, self.today);
            let streak = if current > 0 {
                format!("◆ {current}d   best {longest}d")
            } else {
                format!("◇ 0d   best {longest}d")
            };
            painter.text(
                pos2(rect.left() + 14.0, rect.top() + 52.0),
                Align2::LEFT_CENTER,
                streak,
                mono(8.5),
                if current > 0 { p.accent } else { p.muted },
            );
        }

        let checkbox_hit = response.clicked()
            && response
                .interact_pointer_pos()
                .is_some_and(|pos| check.expand(3.0).contains(pos));

        if response.double_clicked() && !checkbox_hit {
            self.open_habit_editor(Some(habit.id));
        } else if checkbox_hit {
            self.selection = Some(Selection::Habit(habit.id));
            self.focus = Focus::Habits;
            self.toggle_completion(habit.id, self.selected_date);
        } else if response.clicked() {
            self.selection = Some(Selection::Habit(habit.id));
            self.focus = Focus::Habits;
        }
    }
}

fn flat_icon_button(
    ui: &Ui,
    rect: Rect,
    glyph: &str,
    font: FontId,
    p: Palette,
    id: Id,
    danger: bool,
) -> Response {
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(
            rect,
            CornerRadius::ZERO,
            if danger {
                with_alpha(p.red, 40)
            } else {
                with_alpha(p.lighter_background, 170)
            },
        );
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        font,
        if danger && response.hovered() {
            p.red
        } else if response.hovered() {
            p.bright_foreground
        } else {
            p.dark_foreground
        },
    );
    response
}

fn flat_label_button(
    ui: &Ui,
    rect: Rect,
    label: &str,
    font: FontId,
    p: Palette,
    active: bool,
    id: Id,
) -> Response {
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if response.hovered() || active {
        ui.painter().rect_filled(
            rect.shrink(1.0),
            CornerRadius::ZERO,
            if active {
                with_alpha(p.selection, 120)
            } else {
                with_alpha(p.lighter_background, 150)
            },
        );
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        if active {
            p.accent
        } else if response.hovered() {
            p.bright_foreground
        } else {
            p.dark_foreground
        },
    );
    response
}

fn paint_checkbox(ui: &Ui, rect: Rect, checked: bool, color: Color32, p: Palette) {
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        CornerRadius::ZERO,
        if checked {
            with_alpha(color, 230)
        } else {
            p.dark_background
        },
    );
    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, if checked { color } else { p.muted }),
        StrokeKind::Inside,
    );
    if checked {
        let stroke = Stroke::new(1.4, p.darker_background);
        painter.line_segment(
            [
                pos2(rect.left() + 3.0, rect.center().y),
                pos2(rect.left() + 5.5, rect.bottom() - 3.5),
            ],
            stroke,
        );
        painter.line_segment(
            [
                pos2(rect.left() + 5.5, rect.bottom() - 3.5),
                pos2(rect.right() - 3.0, rect.top() + 3.5),
            ],
            stroke,
        );
    }
}

// ---------------------------------------------------------------------------
// Calendar
// ---------------------------------------------------------------------------

impl OmabitsApp {
    fn calendar(&mut self, ui: &mut Ui) {
        let p = self.config.theme.palette;
        let area = ui.max_rect();
        let days = self.visible_dates();
        let day_view = self.view == ViewMode::Day;
        let header_height = if day_view {
            DAY_HEADER_HEIGHT
        } else {
            WEEK_HEADER_HEIGHT
        };

        ui.painter()
            .rect_filled(area, CornerRadius::ZERO, p.background);
        let header = Rect::from_min_size(area.min, vec2(area.width(), header_height));
        let body = Rect::from_min_max(pos2(area.left(), area.top() + header_height), area.max);
        let grid = Rect::from_min_max(
            pos2(body.left() + GUTTER_WIDTH, body.top() + 8.0),
            pos2(
                (body.right() - 12.0).max(body.left() + GUTTER_WIDTH + 40.0),
                (body.bottom() - 10.0).max(body.top() + 80.0),
            ),
        );
        let (range_start, range_end) = self.range();

        {
            let painter = ui.painter();
            painter.hline(
                header.x_range(),
                header.bottom() - 0.5,
                Stroke::new(1.0, p.border_soft),
            );
        }

        let grid_response = ui.interact(grid, Id::unique("calendar-grid"), Sense::click_and_drag());

        let mut layouts = Vec::with_capacity(days.len());
        for (index, date) in days.iter().enumerate() {
            let column = if day_view {
                Rect::from_min_max(
                    pos2(grid.left() + 4.0, grid.top()),
                    pos2(grid.right() - 4.0, grid.bottom()),
                )
            } else {
                let width = grid.width() / days.len() as f32;
                Rect::from_min_max(
                    pos2(grid.left() + index as f32 * width + 2.0, grid.top()),
                    pos2(
                        grid.left() + (index as f32 + 1.0) * width - 2.0,
                        grid.bottom(),
                    ),
                )
            };
            let items = self.items_for(*date);
            layouts.push(build_day_layout(
                *date,
                column,
                grid,
                range_start,
                range_end,
                items,
                day_view,
            ));
        }

        self.paint_time_grid(ui, grid, &days, day_view, range_start, range_end, p);

        let pointer = ui.input(|input| input.pointer.hover_pos());
        let press_origin = ui.input(|input| input.pointer.press_origin());
        let over_item = pointer.is_some_and(|pos| {
            layouts
                .iter()
                .any(|layout| layout.rects.iter().any(|rect| rect.contains(pos)))
        });
        let press_started_over_item = press_origin.is_some_and(|pos| {
            layouts
                .iter()
                .any(|layout| layout.rects.iter().any(|rect| rect.contains(pos)))
        });

        self.update_range_drag(
            ui,
            &grid_response,
            grid,
            &days,
            (range_start, range_end),
            day_view,
            press_started_over_item,
        );

        let hover_slot = if self.drag.is_none() && self.range_drag.is_none() && !over_item {
            pointer.filter(|pos| grid.contains(*pos)).map(|pos| {
                let date = if day_view {
                    days[0]
                } else {
                    date_at_x(pos.x, grid, days[0], days.len())
                };
                let minute = snap_minute(y_to_minute(pos.y, grid, range_start, range_end), 15)
                    .clamp(range_start, (range_end - 15).max(range_start));
                (date, minute)
            })
        } else {
            None
        };

        if let Some(draft) = self.range_drag {
            let index = days.iter().position(|day| *day == draft.date).unwrap_or(0);
            let column = if day_view {
                layouts[0].column
            } else {
                layouts[index].column
            };
            paint_range_draft(ui, column, draft, range_start, range_end, p);
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        } else if let Some((date, minute)) = hover_slot {
            let index = days.iter().position(|day| *day == date).unwrap_or(0);
            let column = if day_view {
                layouts[0].column
            } else {
                layouts[index].column
            };
            paint_ghost(ui, column, minute, range_start, range_end, p);
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }

        let selected = self.selection;
        for layout in &layouts {
            for (item, rect) in layout.items.iter().zip(layout.rects.iter()) {
                paint_cal_item(
                    ui,
                    item,
                    *rect,
                    p,
                    selected == Some(item_selection(item)),
                    pointer,
                    day_view,
                );
            }
        }

        for layout in &layouts {
            if layout.date == self.today
                && self.now_minute >= range_start
                && self.now_minute <= range_end
            {
                let y = minute_to_y(self.now_minute, grid, range_start, range_end);
                let painter = ui.painter();
                painter.hline(
                    layout.column.x_range(),
                    y,
                    Stroke::new(1.0, with_alpha(p.accent, 220)),
                );
                painter.circle_filled(pos2(layout.column.left() + 2.0, y), 2.5, p.accent);
            }
        }

        if day_view {
            self.paint_day_header(ui, header, p);
        } else {
            self.paint_week_header(ui, header, grid, &days, p);
        }

        for layout in &layouts {
            for (item, rect) in layout.items.iter().zip(layout.rects.iter()) {
                self.interact_cal_item(
                    ui,
                    item,
                    *rect,
                    grid,
                    &days,
                    range_start,
                    range_end,
                    day_view,
                );
            }
        }

        if !day_view {
            for (index, date) in days.iter().enumerate() {
                let column = header_column(header, grid, index, days.len());
                let response = ui
                    .interact(column, Id::unique(("day-header", date)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if response.clicked() {
                    self.selected_date = *date;
                    self.focus = Focus::Calendar;
                }
            }
        }

        if grid_response.clicked()
            && let Some(pos) = grid_response.interact_pointer_pos()
        {
            let over_item = layouts
                .iter()
                .any(|layout| layout.rects.iter().any(|rect| rect.contains(pos)));
            if !over_item {
                let date = if day_view {
                    days[0]
                } else {
                    date_at_x(pos.x, grid, days[0], days.len())
                };
                let minute = snap_minute(y_to_minute(pos.y, grid, range_start, range_end), 15)
                    .clamp(range_start, (range_end - 15).max(range_start));
                let duration = 60.min(range_end - minute).max(15);
                self.selected_date = date;
                self.focus = Focus::Calendar;
                self.open_block_editor(None, Some((date, minute, duration)));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn update_range_drag(
        &mut self,
        ui: &Ui,
        response: &Response,
        grid: Rect,
        dates: &[NaiveDate],
        range: (i32, i32),
        day_view: bool,
        press_started_over_item: bool,
    ) {
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let press_origin = ui.input(|input| input.pointer.press_origin());
        let latest_start = (range.1 - 15).max(range.0);

        if response.drag_started()
            && !press_started_over_item
            && self.drag.is_none()
            && let Some(pos) = press_origin.or(pointer)
        {
            let date = if day_view {
                dates[0]
            } else {
                date_at_x(pos.x, grid, dates[0], dates.len())
            };
            let minute = snap_minute(y_to_minute(pos.y, grid, range.0, range.1), 15)
                .clamp(range.0, latest_start);
            self.range_drag = Some(RangeDrag {
                date,
                anchor_minute: minute,
                cursor_minute: minute,
            });
            self.selected_date = date;
            self.focus = Focus::Calendar;
        }

        if response.dragged()
            && let Some(drag) = self.range_drag.as_mut()
            && let Some(pos) = pointer
        {
            drag.cursor_minute =
                snap_minute(y_to_minute(pos.y, grid, range.0, range.1), 15).clamp(range.0, range.1);
        }

        if response.drag_stopped()
            && let Some(mut drag) = self.range_drag.take()
        {
            if let Some(pos) = pointer {
                drag.cursor_minute = snap_minute(y_to_minute(pos.y, grid, range.0, range.1), 15)
                    .clamp(range.0, range.1);
            }
            let (start, end) = drag.bounds(range);
            let duration = (end - start).max(15);
            self.selected_date = drag.date;
            self.focus = Focus::Calendar;
            self.open_block_editor(None, Some((drag.date, start, duration)));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_time_grid(
        &self,
        ui: &Ui,
        grid: Rect,
        days: &[NaiveDate],
        day_view: bool,
        range_start: i32,
        range_end: i32,
        p: Palette,
    ) {
        let painter = ui.painter();

        if !day_view {
            for (index, date) in days.iter().enumerate() {
                let column = grid_column(grid, index, days.len());
                if matches!(date.weekday(), Weekday::Sat | Weekday::Sun) {
                    painter.rect_filled(
                        column,
                        CornerRadius::ZERO,
                        with_alpha(p.dark_background, 110),
                    );
                }
                if *date == self.today {
                    painter.rect_filled(column, CornerRadius::ZERO, with_alpha(p.accent, 10));
                } else if *date == self.selected_date {
                    painter.rect_filled(column, CornerRadius::ZERO, with_alpha(p.selection, 22));
                }
                if index > 0 {
                    painter.vline(
                        column.left(),
                        grid.y_range(),
                        Stroke::new(1.0, with_alpha(p.border, 140)),
                    );
                }
            }
        }

        for hour in (range_start / 60)..=(range_end / 60) {
            let y = minute_to_y(hour * 60, grid, range_start, range_end);
            painter.hline(
                grid.x_range(),
                y,
                Stroke::new(
                    1.0,
                    if hour * 60 == range_start || hour * 60 == range_end {
                        p.border
                    } else {
                        p.border_soft
                    },
                ),
            );
            if hour < range_end / 60 {
                let half = minute_to_y(hour * 60 + 30, grid, range_start, range_end);
                painter.hline(
                    grid.x_range(),
                    half,
                    Stroke::new(1.0, with_alpha(p.border_soft, 90)),
                );
            }
            painter.text(
                pos2(grid.left() - 10.0, y),
                Align2::RIGHT_CENTER,
                format!("{hour:02}:00"),
                mono(8.5),
                p.muted,
            );
        }
    }

    fn paint_day_header(&self, ui: &Ui, header: Rect, p: Palette) {
        let (due, done, blocks) = self.day_stats(self.selected_date);
        let painter = ui.painter();
        painter.text(
            pos2(header.left() + 16.0, header.center().y),
            Align2::LEFT_CENTER,
            "SCHEDULE",
            mono(9.0),
            p.muted,
        );
        painter.text(
            pos2(header.right() - 16.0, header.center().y),
            Align2::RIGHT_CENTER,
            format!("{due} habits · {blocks} blocks · {done}/{due} done"),
            mono(8.5),
            if due > 0 && done == due {
                p.accent
            } else {
                p.dark_foreground
            },
        );
    }

    fn paint_week_header(&self, ui: &Ui, header: Rect, grid: Rect, days: &[NaiveDate], p: Palette) {
        let painter = ui.painter();
        painter.text(
            pos2(header.left() + 16.0, header.center().y),
            Align2::LEFT_CENTER,
            "WEEK",
            mono(9.0),
            p.muted,
        );

        for (index, date) in days.iter().enumerate() {
            let column = header_column(header, grid, index, days.len());
            let rect = Rect::from_min_max(
                pos2(column.left(), header.top() + 3.0),
                pos2(column.right(), header.bottom() - 1.0),
            );
            let today = *date == self.today;
            let selected = *date == self.selected_date;
            if selected {
                painter.rect_filled(rect, CornerRadius::ZERO, with_alpha(p.selection, 55));
            }
            painter.text(
                pos2(rect.left() + 7.0, rect.top() + 10.0),
                Align2::LEFT_CENTER,
                date.format("%a").to_string().to_uppercase(),
                mono(8.0),
                if today { p.accent } else { p.muted },
            );
            painter.text(
                pos2(rect.left() + 7.0, rect.top() + 30.0),
                Align2::LEFT_CENTER,
                format!("{:02}", date.day()),
                sans_bold(15.0),
                if today { p.accent } else { p.bright_foreground },
            );
            let (due, done, _) = self.day_stats(*date);
            if rect.width() > 86.0 {
                painter.text(
                    pos2(rect.right() - 7.0, rect.top() + 30.0),
                    Align2::RIGHT_CENTER,
                    format!("{done}/{due}"),
                    mono(8.0),
                    p.dark_foreground,
                );
            }
            if selected {
                painter.hline(
                    rect.x_range(),
                    rect.bottom() - 1.0,
                    Stroke::new(2.0, p.accent),
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn interact_cal_item(
        &mut self,
        ui: &Ui,
        item: &CalItem,
        rect: Rect,
        grid: Rect,
        dates: &[NaiveDate],
        range_start: i32,
        range_end: i32,
        day_view: bool,
    ) {
        let pointer = ui.input(|input| input.pointer.hover_pos());
        let check = habit_check_rect(item, rect, day_view);
        let near_bottom = item.kind == ItemKind::Block
            && pointer.is_some_and(|pos| rect.contains(pos) && pos.y >= rect.bottom() - 7.0);
        let id = match item.kind {
            ItemKind::Habit => Id::unique(("cal-habit", item.date, item.id)),
            ItemKind::Block => Id::unique(("cal-block", item.date, item.id)),
        };
        let sense = if item.kind == ItemKind::Block {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let response = ui.interact(rect, id, sense).on_hover_cursor(
            if item.kind == ItemKind::Block && near_bottom {
                CursorIcon::ResizeVertical
            } else if item.kind == ItemKind::Block {
                CursorIcon::Grab
            } else {
                CursorIcon::PointingHand
            },
        );

        match item.kind {
            ItemKind::Habit => {
                let check_hit = response.clicked()
                    && check.is_some_and(|check| {
                        response
                            .interact_pointer_pos()
                            .is_some_and(|pos| check.expand(3.0).contains(pos))
                    });
                if response.double_clicked() && !check_hit {
                    self.open_habit_editor(Some(item.id));
                } else if check_hit {
                    self.selection = Some(Selection::Habit(item.id));
                    self.selected_date = item.date;
                    self.focus = Focus::Calendar;
                    self.toggle_completion(item.id, item.date);
                } else if response.clicked() {
                    self.selection = Some(Selection::Habit(item.id));
                    self.selected_date = item.date;
                    self.focus = Focus::Calendar;
                }
            }
            ItemKind::Block => {
                if response.drag_started() {
                    let pointer = ui.input(|input| input.pointer.interact_pos()).or(pointer);
                    if let Some(block) = self.blocks.iter().find(|block| block.id == item.id) {
                        let near_bottom = pointer.is_some_and(|pos| pos.y >= rect.bottom() - 7.0);
                        let mode = if near_bottom {
                            DragMode::Resize
                        } else {
                            DragMode::Move
                        };
                        let grab_offset = if mode == DragMode::Move {
                            pointer.map_or(0, |pos| {
                                (y_to_minute(pos.y, grid, range_start, range_end)
                                    - block.start_minute)
                                    .max(0)
                            })
                        } else {
                            0
                        };
                        self.drag = Some(DragState {
                            block_id: item.id,
                            mode,
                            grab_offset,
                            moved: false,
                        });
                        self.selection = Some(Selection::Block(item.id));
                        self.selected_date = item.date;
                        self.focus = Focus::Calendar;
                    }
                }
                if response.dragged()
                    && let Some(pos) = ui.input(|input| input.pointer.interact_pos())
                {
                    self.update_drag(pos, grid, dates, (range_start, range_end), day_view);
                }
                if response.drag_stopped() {
                    self.finish_drag();
                }
                if response.double_clicked() {
                    self.open_block_editor(Some(item.id), None);
                } else if response.clicked() {
                    self.selection = Some(Selection::Block(item.id));
                    self.selected_date = item.date;
                    self.focus = Focus::Calendar;
                }
            }
        }

        if item.kind == ItemKind::Block && response.hovered() {
            ui.ctx().set_cursor_icon(if near_bottom {
                CursorIcon::ResizeVertical
            } else {
                CursorIcon::Grab
            });
        }
    }

    fn update_drag(
        &mut self,
        pointer: Pos2,
        grid: Rect,
        dates: &[NaiveDate],
        range: (i32, i32),
        day_view: bool,
    ) {
        let Some(drag) = self.drag else {
            return;
        };
        let minute = y_to_minute(pointer.y, grid, range.0, range.1);
        let date = if day_view {
            dates[0]
        } else {
            date_at_x(pointer.x, grid, dates[0], dates.len())
        };
        let Some(block) = self.blocks.iter().find(|block| block.id == drag.block_id) else {
            return;
        };
        let duration = block.duration_minutes;
        let start = block.start_minute;

        let (new_start, new_duration) = match drag.mode {
            DragMode::Move => {
                let max_start = (range.1 - duration).max(range.0);
                (
                    snap_minute(minute - drag.grab_offset, 15).clamp(range.0, max_start),
                    duration,
                )
            }
            DragMode::Resize => {
                let max_duration = (range.1 - start).max(15);
                (
                    start,
                    snap_minute(minute - start, 15).clamp(15, max_duration),
                )
            }
        };

        if let Some(block) = self
            .blocks
            .iter_mut()
            .find(|block| block.id == drag.block_id)
        {
            block.start_minute = new_start;
            block.duration_minutes = new_duration;
            block.date = date;
        }
        self.selected_date = date;
        if let Some(drag) = self.drag.as_mut() {
            drag.moved = true;
        }
    }

    fn finish_drag(&mut self) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        if !drag.moved {
            return;
        }
        let Some(block) = self
            .blocks
            .iter()
            .find(|block| block.id == drag.block_id)
            .cloned()
        else {
            return;
        };
        match self.db.update_block(&block) {
            Ok(()) => {
                self.selection = Some(Selection::Block(drag.block_id));
                self.selected_date = block.date;
                self.set_ok(if drag.mode == DragMode::Resize {
                    "block resized"
                } else {
                    "block moved"
                });
            }
            Err(error) => {
                self.set_error(format!("Could not move block: {error}"));
                self.reload_blocks();
            }
        }
    }
}

fn item_selection(item: &CalItem) -> Selection {
    match item.kind {
        ItemKind::Habit => Selection::Habit(item.id),
        ItemKind::Block => Selection::Block(item.id),
    }
}

fn grid_column(grid: Rect, index: usize, count: usize) -> Rect {
    let width = grid.width() / count as f32;
    Rect::from_min_max(
        pos2(grid.left() + index as f32 * width, grid.top()),
        pos2(grid.left() + (index as f32 + 1.0) * width, grid.bottom()),
    )
}

fn header_column(header: Rect, grid: Rect, index: usize, count: usize) -> Rect {
    let width = grid.width() / count as f32;
    Rect::from_min_max(
        pos2(grid.left() + index as f32 * width, header.top()),
        pos2(grid.left() + (index as f32 + 1.0) * width, header.bottom()),
    )
}

fn build_day_layout(
    date: NaiveDate,
    column: Rect,
    grid: Rect,
    range_start: i32,
    range_end: i32,
    mut items: Vec<CalItem>,
    split_lanes: bool,
) -> DayLayout {
    if split_lanes {
        assign_lanes(&mut items);
    } else {
        for item in &mut items {
            item.lane = 0;
            item.lanes = 1;
        }
    }
    let rects = items
        .iter()
        .map(|item| item_rect(item, column, grid, range_start, range_end))
        .collect();
    DayLayout {
        date,
        column,
        items,
        rects,
    }
}

fn assign_lanes(items: &mut [CalItem]) {
    let mut lane_ends: Vec<i32> = Vec::new();
    for item in items.iter_mut() {
        let lane = lane_ends
            .iter()
            .position(|end| *end <= item.start)
            .unwrap_or_else(|| {
                lane_ends.push(item.end);
                lane_ends.len() - 1
            });
        lane_ends[lane] = item.end;
        item.lane = lane;
    }

    let mut start = 0;
    while start < items.len() {
        let mut max_end = items[start].end;
        let mut end = start + 1;
        while end < items.len() && items[end].start < max_end {
            max_end = max_end.max(items[end].end);
            end += 1;
        }
        let lanes = items[start..end]
            .iter()
            .map(|item| item.lane)
            .max()
            .unwrap_or(0)
            + 1;
        for item in &mut items[start..end] {
            item.lanes = lanes;
        }
        start = end;
    }
}

fn item_rect(item: &CalItem, column: Rect, grid: Rect, range_start: i32, range_end: i32) -> Rect {
    let item_start = item.start.clamp(range_start, range_end);
    let item_end = item.end.clamp(range_start, range_end).max(item_start + 1);
    let y0 = minute_to_y(item_start, grid, range_start, range_end) + 1.0;
    let y1 = (minute_to_y(item_end, grid, range_start, range_end) - 1.0)
        .max(y0 + 3.0)
        .min(grid.bottom());
    let lanes = item.lanes.max(1) as f32;
    let lane_width = column.width() / lanes;
    let left = column.left() + item.lane as f32 * lane_width + if lanes > 1.0 { 1.0 } else { 0.0 };
    let right = (left + lane_width - 2.0).max(left + 8.0);
    Rect::from_min_max(pos2(left, y0.min(grid.bottom())), pos2(right, y1))
}

fn minute_to_y(minute: i32, grid: Rect, range_start: i32, range_end: i32) -> f32 {
    let span = (range_end - range_start).max(1) as f32;
    grid.top()
        + ((minute.clamp(range_start, range_end) - range_start) as f32 / span) * grid.height()
}

fn y_to_minute(y: f32, grid: Rect, range_start: i32, range_end: i32) -> i32 {
    if grid.height() <= 0.0 {
        return range_start;
    }
    let fraction = ((y - grid.top()) / grid.height()).clamp(0.0, 1.0);
    range_start + (fraction * (range_end - range_start) as f32).round() as i32
}

fn date_at_x(x: f32, grid: Rect, start: NaiveDate, days: usize) -> NaiveDate {
    if days == 0 || grid.width() <= 0.0 {
        return start;
    }
    let width = grid.width() / days as f32;
    let index = (((x - grid.left()) / width).floor() as i32).clamp(0, days as i32 - 1) as i64;
    start + ChronoDuration::days(index)
}

fn snapped_range(
    anchor_minute: i32,
    cursor_minute: i32,
    range_start: i32,
    range_end: i32,
) -> (i32, i32) {
    let latest_start = (range_end - 15).max(range_start);
    let anchor = snap_minute(anchor_minute, 15).clamp(range_start, latest_start);
    let cursor = snap_minute(cursor_minute, 15).clamp(range_start, range_end);
    let start = anchor.min(cursor);
    let end = anchor.max(cursor).max(start + 15).min(range_end).max(start);
    (start, end)
}

fn habit_check_rect(item: &CalItem, rect: Rect, day_view: bool) -> Option<Rect> {
    if item.kind != ItemKind::Habit || !day_view || rect.width() < 170.0 || rect.height() < 24.0 {
        return None;
    }
    Some(Rect::from_min_size(
        pos2(rect.right() - 18.0, rect.top() + 6.0),
        Vec2::splat(11.0),
    ))
}

fn paint_cal_item(
    ui: &Ui,
    item: &CalItem,
    rect: Rect,
    p: Palette,
    selected: bool,
    pointer: Option<Pos2>,
    day_view: bool,
) {
    let hovered = pointer.is_some_and(|pos| rect.contains(pos));
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        CornerRadius::ZERO,
        with_alpha(
            item.color,
            if selected {
                70
            } else if hovered {
                46
            } else {
                30
            },
        ),
    );
    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(
            1.0,
            with_alpha(item.color, if selected { 220 } else { 120 }),
        ),
        StrokeKind::Inside,
    );
    painter.rect_filled(
        Rect::from_min_size(rect.min, vec2(2.5, rect.height())),
        CornerRadius::ZERO,
        item.color,
    );
    if selected {
        painter.rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.5, p.bright_foreground),
            StrokeKind::Inside,
        );
    }
    if item.kind == ItemKind::Block
        && hovered
        && pointer.is_some_and(|pos| pos.y >= rect.bottom() - 7.0)
    {
        let y = rect.bottom() - 2.0;
        let cx = rect.center().x;
        painter.line_segment(
            [pos2(cx - 8.0, y), pos2(cx + 8.0, y)],
            Stroke::new(2.0, p.bright_foreground),
        );
    }

    let check = habit_check_rect(item, rect, day_view);
    let title_right = if check.is_some() {
        rect.right() - 26.0
    } else {
        rect.right() - 6.0
    };
    let clip = Rect::from_min_max(
        pos2(rect.left() + 7.0, rect.top() + 2.0),
        pos2(title_right, rect.bottom() - 2.0),
    );
    let text = painter.with_clip_rect(clip);
    text.text(
        pos2(rect.left() + 7.0, rect.top() + 5.0),
        Align2::LEFT_TOP,
        &item.title,
        sans_bold(if rect.height() >= 34.0 { 11.5 } else { 10.0 }),
        if item.completed {
            p.foreground
        } else {
            p.bright_foreground
        },
    );
    if rect.height() >= 34.0 && rect.width() > 70.0 {
        text.text(
            pos2(rect.left() + 7.0, rect.top() + 21.0),
            Align2::LEFT_TOP,
            &item.time,
            mono(8.3),
            p.dark_foreground,
        );
    }

    if let Some(check) = check {
        painter.rect_filled(
            check,
            CornerRadius::ZERO,
            if item.completed {
                with_alpha(item.color, 230)
            } else {
                p.dark_background
            },
        );
        painter.rect_stroke(
            check,
            CornerRadius::ZERO,
            Stroke::new(
                1.0,
                if item.completed {
                    item.color
                } else {
                    with_alpha(item.color, 150)
                },
            ),
            StrokeKind::Inside,
        );
        if item.completed {
            let stroke = Stroke::new(1.4, p.darker_background);
            painter.line_segment(
                [
                    pos2(check.left() + 2.5, check.center().y),
                    pos2(check.left() + 4.5, check.bottom() - 2.5),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(check.left() + 4.5, check.bottom() - 2.5),
                    pos2(check.right() - 2.5, check.top() + 2.5),
                ],
                stroke,
            );
        }
    } else if item.kind == ItemKind::Habit && item.completed && rect.width() > 70.0 {
        painter.text(
            pos2(rect.right() - 6.0, rect.top() + 5.0),
            Align2::RIGHT_TOP,
            "✓",
            mono(9.5),
            item.color,
        );
    }
}

fn paint_ghost(ui: &Ui, column: Rect, minute: i32, range_start: i32, range_end: i32, p: Palette) {
    let y0 = minute_to_y(minute, column, range_start, range_end);
    let y1 = minute_to_y((minute + 30).min(range_end), column, range_start, range_end)
        .max(y0 + 8.0)
        .min(column.bottom());
    let rect = Rect::from_min_max(
        pos2(column.left() + 1.0, y0),
        pos2(column.right() - 1.0, y1),
    );
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::ZERO, with_alpha(p.accent, 16));
    painter.hline(
        rect.x_range(),
        y0,
        Stroke::new(1.0, with_alpha(p.accent, 160)),
    );
    let label = if rect.width() >= 80.0 {
        format!("+ {}", format_time(minute))
    } else {
        "+".to_owned()
    };
    painter.with_clip_rect(rect).text(
        pos2(rect.left() + 7.0, y0 + 3.0),
        Align2::LEFT_TOP,
        label,
        mono(8.3),
        p.accent,
    );
}

fn paint_range_draft(
    ui: &Ui,
    column: Rect,
    draft: RangeDrag,
    range_start: i32,
    range_end: i32,
    p: Palette,
) {
    let (start, end) = draft.bounds((range_start, range_end));
    let y0 = minute_to_y(start, column, range_start, range_end) + 1.0;
    let y1 = (minute_to_y(end, column, range_start, range_end) - 1.0).max(y0 + 3.0);
    let rect = Rect::from_min_max(
        pos2(column.left() + 2.0, y0),
        pos2(column.right() - 2.0, y1),
    );
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::ZERO, with_alpha(p.blue, 46));
    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, with_alpha(p.blue, 220)),
        StrokeKind::Inside,
    );
    painter.rect_filled(
        Rect::from_min_size(rect.min, vec2(2.5, rect.height())),
        CornerRadius::ZERO,
        p.blue,
    );
    if rect.height() >= 18.0 {
        painter.with_clip_rect(rect).text(
            pos2(rect.left() + 7.0, rect.top() + 4.0),
            Align2::LEFT_TOP,
            format!("{}–{}", format_time(start), format_time(end)),
            mono(8.5),
            p.bright_foreground,
        );
    }
}

// ---------------------------------------------------------------------------
// Overlays
// ---------------------------------------------------------------------------

impl OmabitsApp {
    fn show_overlay(&mut self, ctx: &Context) {
        if matches!(&self.overlay, Overlay::None) {
            return;
        }
        let overlay = std::mem::replace(&mut self.overlay, Overlay::None);
        match overlay {
            Overlay::None => {}
            Overlay::Welcome(form) => self.show_welcome_modal(ctx, *form),
            Overlay::Habit(form) => self.show_habit_modal(ctx, *form),
            Overlay::Block(form) => self.show_block_modal(ctx, *form),
            Overlay::Help => self.show_help_modal(ctx),
            Overlay::Confirm(confirm) => self.show_confirm_modal(ctx, confirm),
        }
    }

    fn show_welcome_modal(&mut self, ctx: &Context, mut form: WelcomeForm) {
        let p = self.config.theme.palette;
        let mut save = false;
        let mut skip = false;

        let response = egui::Modal::new(Id::unique("welcome"))
            .frame(modal_frame(p))
            .backdrop_color(Color32::from_rgba_unmultiplied(0, 0, 0, 160))
            .show(ctx, |ui| {
                ui.set_width(430.0);
                if ui.input(|input| input.key_pressed(Key::Enter)) {
                    save = true;
                }
                ui.label(
                    RichText::new("WELCOME")
                        .font(mono(9.5))
                        .color(p.accent)
                        .extra_letter_spacing(0.8),
                );
                ui.add_space(3.0);
                ui.label(
                    RichText::new("What should we call you?")
                        .font(sans_bold(19.0))
                        .color(p.bright_foreground),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Personalize your habit rail. You can skip this anytime.")
                        .font(sans(11.5))
                        .color(p.dark_foreground),
                );

                field_label(ui, p, "YOUR NAME");
                let name = text_input(ui, p, &mut form.name, 418.0, "welcome-name", false);
                if form.focus_name {
                    name.request_focus();
                    form.focus_name = false;
                }
                if name.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                    save = true;
                }

                ui.add_space(18.0);
                modal_actions(ui, |ui| {
                    if modal_button(ui, p, "START", 82.0, true, false).clicked() {
                        save = true;
                    }
                    if modal_button(ui, p, "SKIP", 78.0, false, false).clicked() {
                        skip = true;
                    }
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new("ENTER continue   ·   ESC skip")
                        .font(mono(8.5))
                        .color(p.muted),
                );
            });

        if response.should_close() || skip {
            if let Err(error) = self.db.set_meta("user_name", "") {
                self.set_error(format!("Could not save name: {error}"));
            }
            self.user_name = None;
            self.overlay = Overlay::None;
            return;
        }
        if save {
            let trimmed = form.name.trim().to_owned();
            if let Err(error) = self.db.set_meta("user_name", &trimmed) {
                self.set_error(format!("Could not save name: {error}"));
            }
            self.user_name = (!trimmed.is_empty()).then_some(trimmed);
            self.overlay = Overlay::None;
            return;
        }
        self.overlay = Overlay::Welcome(Box::new(form));
    }

    fn show_habit_modal(&mut self, ctx: &Context, mut form: HabitForm) {
        let p = self.config.theme.palette;
        let editing = form.id.is_some();
        let mut save = false;
        let mut cancel = false;
        let mut delete = false;

        let response = egui::Modal::new(Id::unique("habit-editor"))
            .frame(modal_frame(p))
            .backdrop_color(Color32::from_rgba_unmultiplied(0, 0, 0, 150))
            .show(ctx, |ui| {
                ui.set_width(470.0);
                if ui.input(|input| input.key_pressed(Key::Enter)) {
                    save = true;
                }
                ui.label(
                    RichText::new(if editing { "EDIT HABIT" } else { "NEW HABIT" })
                        .font(mono(9.5))
                        .color(p.accent)
                        .extra_letter_spacing(0.8),
                );
                ui.add_space(3.0);
                ui.label(
                    RichText::new(if editing {
                        "Tune the ritual"
                    } else {
                        "A small promise, repeated"
                    })
                    .font(sans_bold(19.0))
                    .color(p.bright_foreground),
                );

                field_label(ui, p, "NAME");
                let name = text_input(ui, p, &mut form.name, 458.0, "habit-name", false);
                if form.focus_name {
                    name.request_focus();
                    form.focus_name = false;
                }
                if name.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                    save = true;
                }

                field_label(ui, p, "DESCRIPTION  ·  OPTIONAL");
                text_input(
                    ui,
                    p,
                    &mut form.description,
                    458.0,
                    "habit-description",
                    false,
                );

                field_label(ui, p, "SCHEDULE");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    text_input(ui, p, &mut form.time, 72.0, "habit-time", true);
                    ui.label(RichText::new("DURATION").font(mono(8.5)).color(p.muted));
                    text_input(ui, p, &mut form.duration, 58.0, "habit-duration", true);
                    ui.label(RichText::new("MIN").font(mono(8.5)).color(p.muted));
                });

                field_label(ui, p, "REPEAT");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if modal_chip(ui, p, "DAILY", 64.0, form.daily).clicked() {
                        form.daily = true;
                        form.days = [true; 7];
                    }
                    if modal_chip(ui, p, "CUSTOM", 72.0, !form.daily).clicked() {
                        if form.days.iter().all(|day| *day) {
                            form.days = [true, true, true, true, true, false, false];
                        }
                        form.daily = false;
                    }
                });
                // Always render the weekday row, even for a daily habit, so the
                // modal never changes height (and never jumps) while editing.
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (index, label) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
                        if modal_chip(ui, p, label, 26.0, form.days[index]).clicked() {
                            form.daily = false;
                            form.days[index] = !form.days[index];
                        }
                    }
                });

                field_label(ui, p, "ACCENT");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for color in p.swatches() {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                        let response = response.on_hover_cursor(CursorIcon::PointingHand);
                        let painter = ui.painter();
                        painter.rect_filled(rect.shrink(2.0), CornerRadius::ZERO, color);
                        let selected = config::parse_hex(&form.color) == Some(color);
                        painter.rect_stroke(
                            rect,
                            CornerRadius::ZERO,
                            Stroke::new(
                                if selected { 1.5 } else { 1.0 },
                                if selected {
                                    p.bright_foreground
                                } else {
                                    p.border_soft
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        if response.clicked() {
                            form.color = config::to_hex(color);
                        }
                    }
                    ui.add_space(4.0);
                    text_input(ui, p, &mut form.color, 88.0, "habit-color", true);
                });

                // Keep the error area reserved so validation does not resize
                // the modal and shift every control under the cursor.
                ui.add_space(8.0);
                ui.add_sized(
                    vec2(470.0, 16.0),
                    egui::Label::new(
                        RichText::new(form.error.as_str())
                            .font(mono(9.5))
                            .color(p.red),
                    ),
                );

                ui.add_space(18.0);
                modal_actions(ui, |ui| {
                    if modal_button(ui, p, "SAVE", 82.0, true, false).clicked() {
                        save = true;
                    }
                    if modal_button(ui, p, "CANCEL", 78.0, false, false).clicked() {
                        cancel = true;
                    }
                    if editing && modal_button(ui, p, "DELETE", 78.0, false, true).clicked() {
                        delete = true;
                    }
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new("ENTER save   ·   ESC cancel")
                        .font(mono(8.5))
                        .color(p.muted),
                );
            });

        let close_requested = response.should_close();
        if close_requested || cancel {
            self.overlay = Overlay::None;
            return;
        }
        if delete && let Some(id) = form.id {
            let name = self
                .habits
                .iter()
                .find(|habit| habit.id == id)
                .map(|habit| habit.name.clone())
                .unwrap_or_else(|| "this habit".to_owned());
            self.overlay = Overlay::Confirm(Confirm {
                kind: ConfirmKind::Habit(id),
                title: format!("Delete “{name}”?"),
                detail: "Its completion history will be removed as well. This cannot be undone."
                    .to_owned(),
            });
            return;
        }
        if save && self.submit_habit_form(&mut form) {
            self.overlay = Overlay::None;
            return;
        }
        self.overlay = Overlay::Habit(Box::new(form));
    }

    fn show_block_modal(&mut self, ctx: &Context, mut form: BlockForm) {
        let p = self.config.theme.palette;
        let editing = form.id.is_some();
        let mut save = false;
        let mut cancel = false;
        let mut delete = false;

        let response = egui::Modal::new(Id::unique("block-editor"))
            .frame(modal_frame(p))
            .backdrop_color(Color32::from_rgba_unmultiplied(0, 0, 0, 150))
            .show(ctx, |ui| {
                ui.set_width(430.0);
                if ui.input(|input| input.key_pressed(Key::Enter)) {
                    save = true;
                }
                ui.label(
                    RichText::new(if editing { "EDIT BLOCK" } else { "NEW BLOCK" })
                        .font(mono(9.5))
                        .color(p.blue)
                        .extra_letter_spacing(0.8),
                );
                ui.add_space(3.0);
                ui.label(
                    RichText::new(if editing {
                        "Reshape the day"
                    } else {
                        "Reserve a slice of time"
                    })
                    .font(sans_bold(19.0))
                    .color(p.bright_foreground),
                );

                field_label(ui, p, "TITLE");
                let title = text_input(ui, p, &mut form.title, 418.0, "block-title", false);
                if form.focus_title {
                    title.request_focus();
                    form.focus_title = false;
                }
                if title.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                    save = true;
                }

                field_label(ui, p, "DATE");
                text_input(ui, p, &mut form.date, 118.0, "block-date", true);

                field_label(ui, p, "TIME");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(RichText::new("START").font(mono(8.5)).color(p.muted));
                    text_input(ui, p, &mut form.time, 68.0, "block-time", true);
                    ui.label(RichText::new("END").font(mono(8.5)).color(p.muted));
                    text_input(ui, p, &mut form.end_time, 68.0, "block-end-time", true);
                });

                field_label(ui, p, "ACCENT");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for color in p.swatches() {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                        let response = response.on_hover_cursor(CursorIcon::PointingHand);
                        let painter = ui.painter();
                        painter.rect_filled(rect.shrink(2.0), CornerRadius::ZERO, color);
                        let selected = config::parse_hex(&form.color) == Some(color);
                        painter.rect_stroke(
                            rect,
                            CornerRadius::ZERO,
                            Stroke::new(
                                if selected { 1.5 } else { 1.0 },
                                if selected {
                                    p.bright_foreground
                                } else {
                                    p.border_soft
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        if response.clicked() {
                            form.color = config::to_hex(color);
                        }
                    }
                    ui.add_space(4.0);
                    text_input(ui, p, &mut form.color, 88.0, "block-color", true);
                });

                if !form.error.is_empty() {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(form.error.as_str())
                            .font(mono(9.5))
                            .color(p.red),
                    );
                }

                ui.add_space(18.0);
                modal_actions(ui, |ui| {
                    if modal_button(ui, p, "SAVE", 82.0, true, false).clicked() {
                        save = true;
                    }
                    if modal_button(ui, p, "CANCEL", 78.0, false, false).clicked() {
                        cancel = true;
                    }
                    if editing && modal_button(ui, p, "DELETE", 78.0, false, true).clicked() {
                        delete = true;
                    }
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new("ENTER save   ·   ESC cancel")
                        .font(mono(8.5))
                        .color(p.muted),
                );
            });

        let close_requested = response.should_close();
        if close_requested || cancel {
            self.overlay = Overlay::None;
            return;
        }
        if delete && let Some(id) = form.id {
            let title = self
                .blocks
                .iter()
                .find(|block| block.id == id)
                .map(|block| block.title.clone())
                .unwrap_or_else(|| "this block".to_owned());
            self.overlay = Overlay::Confirm(Confirm {
                kind: ConfirmKind::Block(id),
                title: format!("Delete “{title}”?"),
                detail: "The calendar block will be removed. This cannot be undone.".to_owned(),
            });
            return;
        }
        if save && self.submit_block_form(&mut form) {
            self.overlay = Overlay::None;
            return;
        }
        self.overlay = Overlay::Block(Box::new(form));
    }

    fn show_confirm_modal(&mut self, ctx: &Context, confirm: Confirm) {
        let p = self.config.theme.palette;
        let title = confirm.title.clone();
        let detail = confirm.detail.clone();
        let mut confirmed = false;
        let mut cancelled = false;

        let response = egui::Modal::new(Id::unique("confirm-delete"))
            .frame(modal_frame(p))
            .backdrop_color(Color32::from_rgba_unmultiplied(0, 0, 0, 160))
            .show(ctx, |ui| {
                ui.set_width(390.0);
                ui.label(
                    RichText::new("DELETE")
                        .font(mono(9.5))
                        .color(p.red)
                        .extra_letter_spacing(0.8),
                );
                ui.add_space(3.0);
                ui.label(
                    RichText::new(title)
                        .font(sans_bold(17.0))
                        .color(p.bright_foreground),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(detail)
                        .font(sans(11.5))
                        .color(p.dark_foreground),
                );
                ui.add_space(20.0);
                modal_actions(ui, |ui| {
                    if modal_button(ui, p, "DELETE", 82.0, true, true).clicked() {
                        confirmed = true;
                    }
                    if modal_button(ui, p, "CANCEL", 78.0, false, false).clicked() {
                        cancelled = true;
                    }
                });
            });

        if response.should_close() || cancelled {
            self.overlay = Overlay::None;
            return;
        }
        if confirmed {
            self.delete_confirm(confirm);
            return;
        }
        self.overlay = Overlay::Confirm(confirm);
    }

    fn show_help_modal(&mut self, ctx: &Context) {
        let p = self.config.theme.palette;
        let theme_source = self.config.theme.source.clone();
        let db_path = db::default_db_path();
        let mut close = false;
        let sections: &[(&str, &[(&str, &str)])] = &[
            (
                "NAVIGATION",
                &[
                    ("j / ↓", "Next habit or block"),
                    ("k / ↑", "Previous habit or block"),
                    ("h / ←", "Previous day"),
                    ("l / →", "Next day"),
                    ("page up / down", "Previous / next week"),
                    ("t", "Jump to today"),
                    ("tab", "Day or week view"),
                    ("shift + tab", "Switch habit / calendar focus"),
                ],
            ),
            (
                "HABITS",
                &[
                    ("n", "New habit (in habit focus)"),
                    ("space", "Toggle completion on the selected date"),
                    ("e / enter", "Edit selection"),
                    ("d", "Delete selection"),
                    ("click box", "Toggle completion on the selected date"),
                ],
            ),
            (
                "CALENDAR",
                &[
                    ("n / click grid", "Quick-create a block"),
                    ("drag block", "Move it in time (and day)"),
                    ("drag bottom edge", "Resize the block"),
                    ("shift + j / k", "Nudge selected block by 15 min"),
                    ("shift + h / l", "Move selected block by one day"),
                    ("d", "Delete selected block"),
                ],
            ),
            (
                "MODALS",
                &[
                    ("enter", "Save"),
                    ("esc", "Cancel / close"),
                    ("? ", "This reference"),
                ],
            ),
        ];

        let response = egui::Modal::new(Id::unique("help"))
            .frame(modal_frame(p))
            .backdrop_color(Color32::from_rgba_unmultiplied(0, 0, 0, 150))
            .show(ctx, |ui| {
                ui.set_width(620.0);
                ui.label(
                    RichText::new("KEYBOARD")
                        .font(mono(9.5))
                        .color(p.accent)
                        .extra_letter_spacing(0.8),
                );
                ui.add_space(3.0);
                ui.label(
                    RichText::new("Everything is a keystroke away")
                        .font(sans_bold(19.0))
                        .color(p.bright_foreground),
                );

                for (section, rows) in sections {
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(*section)
                            .font(mono(8.5))
                            .color(p.muted)
                            .extra_letter_spacing(0.8),
                    );
                    ui.add_space(2.0);
                    for (keys, description) in *rows {
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                vec2(158.0, 18.0),
                                egui::Label::new(
                                    RichText::new(*keys).font(mono(9.5)).color(p.accent),
                                ),
                            );
                            ui.label(
                                RichText::new(*description)
                                    .font(sans(11.5))
                                    .color(p.foreground),
                            );
                        });
                    }
                }

                ui.add_space(14.0);
                ui.label(
                    RichText::new("SUPPORT")
                        .font(mono(8.5))
                        .color(p.muted)
                        .extra_letter_spacing(0.8),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if modal_button(ui, p, "BUY ME A COFFEE", 148.0, false, false).clicked() {
                        ctx.open_url(egui::OpenUrl::new_tab(BUY_ME_A_COFFEE_URL));
                    }
                    ui.label(
                        RichText::new("Enjoying Omabits? Support development")
                            .font(sans(11.0))
                            .color(p.dark_foreground),
                    );
                });

                ui.add_space(16.0);
                ui.label(
                    RichText::new(format!("theme  {theme_source}"))
                        .font(mono(8.5))
                        .color(p.muted),
                );
                ui.label(
                    RichText::new(format!("data   {}", db_path.display()))
                        .font(mono(8.5))
                        .color(p.muted),
                );
                ui.add_space(12.0);
                modal_actions(ui, |ui| {
                    if modal_button(ui, p, "CLOSE", 82.0, true, false).clicked() {
                        close = true;
                    }
                });
            });

        if response.should_close() || close {
            self.overlay = Overlay::None;
        } else {
            self.overlay = Overlay::Help;
        }
    }

    fn submit_habit_form(&mut self, form: &mut HabitForm) -> bool {
        form.error.clear();
        let name = form.name.trim().to_owned();
        if name.is_empty() {
            form.error = "Give the habit a name.".to_owned();
            return false;
        }
        let Some(start_minute) = parse_time(&form.time) else {
            form.error = "Time must look like 07:30.".to_owned();
            return false;
        };
        let duration_minutes = match form.duration.trim().parse::<i32>() {
            Ok(value) if (5..=720).contains(&value) => value,
            _ => {
                form.error = "Duration must be between 5 and 720 minutes.".to_owned();
                return false;
            }
        };
        let frequency = if form.daily {
            Frequency::Daily
        } else {
            let days = form
                .days
                .iter()
                .enumerate()
                .filter_map(|(index, selected)| {
                    if *selected {
                        weekday_from_iso((index + 1) as u8)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            if days.is_empty() {
                form.error = "Pick at least one weekday.".to_owned();
                return false;
            }
            Frequency::Weekdays(days)
        };
        let Some(color) = config::normalize_hex(&form.color) else {
            form.error = "Accent must be a hex colour such as #39d353.".to_owned();
            return false;
        };
        let created_at = form
            .id
            .and_then(|id| {
                self.habits
                    .iter()
                    .find(|habit| habit.id == id)
                    .map(|habit| habit.created_at.clone())
            })
            .unwrap_or_else(|| Local::now().to_rfc3339());
        let habit = Habit {
            id: form.id.unwrap_or(0),
            name,
            description: form.description.trim().to_owned(),
            color,
            frequency,
            start_minute,
            duration_minutes,
            created_at,
        };

        let result: Result<i64, rusqlite::Error> = match form.id {
            Some(id) => self.db.update_habit(&habit).map(|()| id),
            None => self.db.insert_habit(&habit),
        };

        match result {
            Ok(id) => {
                self.reload_habits();
                if form.id.is_none() {
                    self.selected_date = self.today;
                }
                self.selection = Some(Selection::Habit(id));
                self.focus = Focus::Habits;
                self.set_ok("habit saved");
                true
            }
            Err(error) => {
                form.error = format!("Could not save: {error}");
                false
            }
        }
    }

    fn submit_block_form(&mut self, form: &mut BlockForm) -> bool {
        form.error.clear();
        let title = form.title.trim().to_owned();
        if title.is_empty() {
            form.error = "Give the block a title.".to_owned();
            return false;
        }
        let Ok(date) = NaiveDate::parse_from_str(form.date.trim(), "%Y-%m-%d") else {
            form.error = "Date must look like 2026-12-06.".to_owned();
            return false;
        };
        let Some(start_minute) = parse_time(&form.time) else {
            form.error = "Start time must look like 09:30.".to_owned();
            return false;
        };
        let Some(end_minute) = parse_block_end(&form.end_time) else {
            form.error = "End time must look like 10:30.".to_owned();
            return false;
        };
        if end_minute <= start_minute {
            form.error = "End time must be after start time.".to_owned();
            return false;
        }
        let duration_minutes = end_minute - start_minute;
        if !(5..=720).contains(&duration_minutes) {
            form.error = "End time must be 5 to 720 minutes after start time.".to_owned();
            return false;
        }
        let Some(color) = config::normalize_hex(&form.color) else {
            form.error = "Accent must be a hex colour such as #58a6ff.".to_owned();
            return false;
        };
        let block = TimeBlock {
            id: form.id.unwrap_or(0),
            title,
            date,
            start_minute,
            duration_minutes,
            color,
        };

        let result: Result<i64, rusqlite::Error> = match form.id {
            Some(id) => self.db.update_block(&block).map(|()| id),
            None => self.db.insert_block(&block),
        };

        match result {
            Ok(id) => {
                self.reload_blocks();
                self.selected_date = date;
                self.selection = Some(Selection::Block(id));
                self.focus = Focus::Calendar;
                self.set_ok("block saved");
                true
            }
            Err(error) => {
                form.error = format!("Could not save: {error}");
                false
            }
        }
    }

    fn delete_confirm(&mut self, confirm: Confirm) {
        match confirm.kind {
            ConfirmKind::Habit(id) => match self.db.delete_habit(id) {
                Ok(()) => {
                    self.completions.remove(&id);
                    self.reload_habits();
                    if self.selection == Some(Selection::Habit(id)) {
                        self.selection = None;
                    }
                    self.set_ok("habit deleted");
                }
                Err(error) => self.set_error(format!("Could not delete habit: {error}")),
            },
            ConfirmKind::Block(id) => match self.db.delete_block(id) {
                Ok(()) => {
                    self.reload_blocks();
                    if self.selection == Some(Selection::Block(id)) {
                        self.selection = None;
                    }
                    self.set_ok("block deleted");
                }
                Err(error) => self.set_error(format!("Could not delete block: {error}")),
            },
        }
        self.overlay = Overlay::None;
    }
}

fn modal_frame(p: Palette) -> Frame {
    Frame::NONE
        .fill(p.dark_background)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::same(22))
        .shadow(egui::Shadow::NONE)
}

fn field_label(ui: &mut Ui, p: Palette, text: &str) {
    ui.add_space(12.0);
    ui.label(
        RichText::new(text)
            .font(mono(8.5))
            .color(p.muted)
            .extra_letter_spacing(0.6),
    );
}

fn text_input(
    ui: &mut Ui,
    p: Palette,
    value: &mut String,
    width: f32,
    id: &'static str,
    monospace: bool,
) -> Response {
    let response = ui.add(
        TextEdit::singleline(value)
            .id(Id::unique(("omabits-input", id)))
            .font(if monospace { mono(11.5) } else { sans(12.5) })
            .text_color(p.bright_foreground)
            .desired_width(width)
            .frame(
                Frame::NONE
                    .fill(p.darker_background)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::symmetric(8, 6)),
            ),
    );
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect,
            CornerRadius::ZERO,
            Stroke::new(1.0, p.accent),
            StrokeKind::Inside,
        );
    }
    response
}

fn modal_chip(ui: &mut Ui, p: Palette, label: &str, width: f32, active: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 24.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        CornerRadius::ZERO,
        if active {
            with_alpha(p.selection, 120)
        } else if response.hovered() {
            with_alpha(p.lighter_background, 150)
        } else {
            Color32::TRANSPARENT
        },
    );
    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(
            1.0,
            if active {
                p.accent
            } else if response.hovered() {
                p.muted
            } else {
                p.border_soft
            },
        ),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        mono(9.0),
        if active {
            p.bright_foreground
        } else {
            p.dark_foreground
        },
    );
    response
}

fn modal_actions(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    // Bound the row height explicitly so right_to_left(Align::Center) does not
    // expand to the modal's available height and grow the Area every frame.
    ui.allocate_ui(vec2(ui.available_width(), 28.0), |ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), add_contents);
    });
}

fn modal_button(
    ui: &mut Ui,
    p: Palette,
    label: &str,
    width: f32,
    primary: bool,
    danger: bool,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let painter = ui.painter();
    let fill = if danger {
        with_alpha(p.red, if response.hovered() { 90 } else { 38 })
    } else if primary {
        with_alpha(p.accent, if response.hovered() { 80 } else { 38 })
    } else if response.hovered() {
        with_alpha(p.lighter_background, 160)
    } else {
        Color32::TRANSPARENT
    };
    painter.rect_filled(rect, CornerRadius::ZERO, fill);
    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(
            1.0,
            if danger {
                p.red
            } else if primary {
                p.accent
            } else {
                p.border
            },
        ),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        mono(9.5),
        if danger {
            p.red
        } else if primary {
            p.accent
        } else if response.hovered() {
            p.bright_foreground
        } else {
            p.foreground
        },
    );
    response
}

// ---------------------------------------------------------------------------
// eframe entry point
// ---------------------------------------------------------------------------

impl eframe::App for OmabitsApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.config
            .theme
            .palette
            .background
            .to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.tick(ui.ctx());
        self.handle_shortcuts(ui.ctx());

        let p = self.config.theme.palette;
        egui::Panel::top("omabits-top")
            .exact_size(TOP_BAR_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::NONE
                    .fill(p.dark_background)
                    .inner_margin(Margin::ZERO),
            )
            .show(ui, |ui| self.top_bar(ui));

        egui::Panel::bottom("omabits-status")
            .exact_size(STATUS_BAR_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::NONE
                    .fill(p.darker_background)
                    .inner_margin(Margin::ZERO),
            )
            .show(ui, |ui| self.status_bar(ui));

        egui::Panel::left("omabits-sidebar")
            .exact_size(SIDEBAR_WIDTH)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::NONE
                    .fill(p.dark_background)
                    .inner_margin(Margin::ZERO),
            )
            .show(ui, |ui| self.sidebar(ui));

        egui::CentralPanel::no_frame()
            .frame(Frame::NONE.fill(p.background))
            .show(ui, |ui| self.calendar(ui));

        self.show_overlay(ui.ctx());

        // Modal text fields are gone once an overlay closes; drop any lingering
        // keyboard focus so global shortcuts start working again immediately.
        if matches!(self.overlay, Overlay::None) {
            ui.ctx().memory_mut(|memory| memory.stop_text_input());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> OmabitsApp {
        let database = Database::open_in_memory().expect("in-memory database");
        OmabitsApp::new(database, AppConfig::load())
    }

    fn sample_habit(today: NaiveDate) -> Habit {
        Habit {
            id: 0,
            name: "Read".to_owned(),
            description: String::new(),
            color: "#39d353".to_owned(),
            frequency: Frequency::Daily,
            start_minute: 9 * 60,
            duration_minutes: 30,
            created_at: today.and_hms_opt(8, 0, 0).unwrap().to_string(),
        }
    }

    #[test]
    fn new_follows_focus() {
        let mut app = app();
        app.focus = Focus::Habits;
        app.new_for_focus();
        assert!(matches!(app.overlay, Overlay::Habit(_)));

        app.focus = Focus::Calendar;
        app.new_for_focus();
        assert!(matches!(app.overlay, Overlay::Block(_)));
    }

    #[test]
    fn range_drag_snaps_and_keeps_minimum_duration() {
        assert_eq!(snapped_range(600, 540, 360, 1320), (540, 600));
        assert_eq!(snapped_range(540, 540, 360, 1320), (540, 555));
        assert_eq!(snapped_range(1320, 1320, 360, 1320), (1305, 1320));
    }

    #[test]
    fn block_form_keeps_the_end_time() {
        let app = app();
        let form = default_block_form(app.config.theme.palette, app.today, 9 * 60, 90);
        assert_eq!(form.time, "09:00");
        assert_eq!(form.end_time, "10:30");

        let block = TimeBlock {
            id: 1,
            title: "Late".to_owned(),
            date: app.today,
            start_minute: 23 * 60,
            duration_minutes: 60,
            color: "#58a6ff".to_owned(),
        };
        assert_eq!(block_form_from(&block).end_time, "24:00");
    }

    #[test]
    fn block_form_saves_the_start_and_end_times() {
        let mut app = app();
        let mut form = default_block_form(app.config.theme.palette, app.today, 9 * 60, 60);
        form.title = "Focus".to_owned();
        form.end_time = "10:15".to_owned();

        assert!(app.submit_block_form(&mut form));
        let block = app.blocks.first().expect("saved block");
        assert_eq!(block.start_minute, 9 * 60);
        assert_eq!(block.duration_minutes, 75);
    }

    #[test]
    fn block_form_rejects_an_end_before_the_start() {
        let mut app = app();
        let mut form = default_block_form(app.config.theme.palette, app.today, 9 * 60, 60);
        form.title = "Focus".to_owned();
        form.end_time = "08:30".to_owned();

        assert!(!app.submit_block_form(&mut form));
        assert_eq!(form.error, "End time must be after start time.");
    }

    #[test]
    fn reminders_fire_at_the_start_minute_only() {
        let mut app = app();
        app.config.notifications.habits = true;
        app.config.notifications.blocks = true;
        app.db
            .insert_habit(&sample_habit(app.today))
            .expect("insert habit");
        app.db
            .insert_block(&TimeBlock {
                id: 0,
                title: "Focus".to_owned(),
                date: app.today,
                start_minute: 9 * 60,
                duration_minutes: 30,
                color: "#58a6ff".to_owned(),
            })
            .expect("insert block");
        app.reload_all();

        let due = app.reminders_at(app.today, 9 * 60);
        assert_eq!(due.len(), 2);
        assert!(due.iter().any(|reminder| reminder.title == "Read"));
        assert!(due.iter().any(|reminder| reminder.title == "Focus"));
        assert!(app.reminders_at(app.today, 9 * 60 + 1).is_empty());
    }

    #[test]
    fn completed_habits_are_not_announced() {
        let mut app = app();
        app.config.notifications.habits = true;
        let habit = sample_habit(app.today);
        let id = app.db.insert_habit(&habit).expect("insert habit");
        app.reload_all();
        app.completions.entry(id).or_default().insert(app.today);

        assert!(app.reminders_at(app.today, 9 * 60).is_empty());
    }

    #[test]
    fn reminder_slots_advance_once_per_minute() {
        let mut app = app();
        assert!(!app.reminder_slot_changed(app.today, 9 * 60));
        assert!(!app.reminder_slot_changed(app.today, 9 * 60));
        assert!(app.reminder_slot_changed(app.today, 9 * 60 + 1));
        assert!(app.reminder_slot_changed(app.today + ChronoDuration::days(1), 0));
    }

    #[test]
    fn toggling_completion_persists() {
        let mut app = app();
        let habit = sample_habit(app.today);
        let id = app.db.insert_habit(&habit).expect("insert habit");
        app.reload_all();
        app.selected_date = app.today;
        app.selection = Some(Selection::Habit(id));

        app.toggle_selected_completion();
        assert!(
            app.completions
                .get(&id)
                .is_some_and(|dates| dates.contains(&app.today))
        );

        app.toggle_selected_completion();
        assert!(
            app.completions
                .get(&id)
                .is_none_or(|dates| !dates.contains(&app.today))
        );
    }

    #[test]
    fn calendar_selection_cycles_through_due_habits() {
        let mut app = app();
        let habit = sample_habit(app.today);
        app.db.insert_habit(&habit).expect("insert habit");
        app.reload_all();
        app.focus = Focus::Calendar;
        app.selected_date = app.today;
        app.selection = None;

        app.select_neighbor(1);
        assert!(matches!(app.selection, Some(Selection::Habit(_))));

        app.select_neighbor(1);
        assert!(matches!(app.selection, Some(Selection::Habit(_))));
    }

    #[test]
    fn habit_modal_size_is_stable() {
        let mut app = app();
        app.focus = Focus::Habits;
        app.new_for_focus();
        let ctx = Context::default();
        let mut raw_input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))),
            ..Default::default()
        };

        let mut sizes = Vec::new();
        for _ in 0..10 {
            let mut out = ctx.run_ui(raw_input.take(), |ui| {
                app.show_overlay(ui.ctx());
            });
            out.textures_delta.clear();
            let area_rect = ctx.memory(|mem| mem.area_rect(Id::unique("habit-editor")));
            sizes.push(area_rect.map(|r| r.size()));
        }
        assert!(
            sizes.last().unwrap().unwrap().x < 600.0,
            "modal grew: {sizes:?}"
        );
        assert!(
            sizes.windows(2).skip(1).all(|w| w[0] == w[1]),
            "habit modal size changed across frames: {sizes:?}"
        );
    }

    #[test]
    fn first_run_shows_welcome_and_persists_name() {
        let db = Database::open_in_memory().expect("in-memory database");
        let fresh = OmabitsApp::new(db, AppConfig::load());
        assert!(matches!(fresh.overlay, Overlay::Welcome(_)));
        assert_eq!(fresh.user_name, None);

        let db = Database::open_in_memory().expect("in-memory database");
        db.set_meta("user_name", "Ezer").unwrap();
        let returning = OmabitsApp::new(db, AppConfig::load());
        assert!(matches!(returning.overlay, Overlay::None));
        assert_eq!(returning.user_name.as_deref(), Some("Ezer"));
    }

    #[test]
    fn welcome_modal_size_is_stable() {
        let mut app = app();
        assert!(matches!(app.overlay, Overlay::Welcome(_)));
        let ctx = Context::default();
        let mut raw_input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))),
            ..Default::default()
        };

        let mut sizes = Vec::new();
        for _ in 0..10 {
            let mut out = ctx.run_ui(raw_input.take(), |ui| {
                app.show_overlay(ui.ctx());
            });
            out.textures_delta.clear();
            let area_rect = ctx.memory(|mem| mem.area_rect(Id::unique("welcome")));
            sizes.push(area_rect.map(|r| r.size()));
        }
        assert!(
            sizes.windows(2).skip(1).all(|w| w[0] == w[1]),
            "welcome modal size changed across frames: {sizes:?}"
        );
    }
}
