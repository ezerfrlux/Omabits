mod config;
mod db;
mod models;
mod notifications;
mod reminders;
mod ui;

use db::Database;
use eframe::egui;

fn main() -> eframe::Result {
    if std::env::args().skip(1).any(|arg| arg == "--notify") {
        return notify_pass();
    }

    let database = match Database::open_default() {
        Ok(database) => database,
        Err(error) => {
            eprintln!("omabits: could not open the database: {error}");
            std::process::exit(1);
        }
    };

    let config = config::AppConfig::load();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("omabits")
            .with_app_id("omabits")
            .with_inner_size([1220.0, 790.0])
            .with_min_inner_size([900.0, 580.0])
            .with_decorations(false)
            .with_transparent(false),
        ..Default::default()
    };

    eframe::run_native(
        "omabits",
        options,
        Box::new(move |creation_context| {
            ui::install(&creation_context.egui_ctx, &config);
            Ok(Box::new(ui::OmabitsApp::new(database, config)))
        }),
    )
}

/// Headless mode used by the systemd timer: deliver what starts now and exit.
fn notify_pass() -> eframe::Result {
    let database = match Database::open_default() {
        Ok(database) => database,
        Err(error) => {
            eprintln!("omabits: could not open the database: {error}");
            std::process::exit(1);
        }
    };
    let config = config::AppConfig::load();

    match reminders::run_once(&database, &config) {
        Ok(sent) => {
            if sent > 0 {
                println!("omabits: sent {sent} reminder(s)");
            }
            Ok(())
        }
        Err(error) => {
            eprintln!("omabits: reminder pass failed: {error}");
            std::process::exit(1);
        }
    }
}
