mod config;
mod db;
mod models;
mod notifications;
mod ui;

use db::Database;
use eframe::egui;

fn main() -> eframe::Result {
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
