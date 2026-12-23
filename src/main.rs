#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
// `EZ_MD_CAPTURE` stays debug-only (review 03 S1); `--render` uses the
// same path in release (R-T1d).
mod capture;
mod compare;
mod config;
mod corner;
mod doc;
mod drive;
mod find;
mod fonts;
mod instance;
mod markdown;
mod onboarding;
mod os;
mod prompts;
mod recovery;
mod render;
mod settings;
mod settings_more;
mod settings_ui;
mod spell;
mod style;
mod tabs;
mod text_menu;
mod theme;
mod toast;
mod ui_bar;
mod views;
mod vision;
mod window;

use eframe::egui;
use std::path::PathBuf;

fn icon() -> Option<egui::IconData> {
    let img = image::load_from_memory_with_format(
        include_bytes!("../assets/logo/ez-md-256.png"),
        image::ImageFormat::Png,
    )
    .ok()?
    .into_rgba8();
    Some(egui::IconData {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    })
}

fn main() -> eframe::Result {
    let started = std::time::Instant::now();
    drive::log_panics();
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let config = settings::config_dir();
    // A theme comparison (R-T1) is checked here, so a bad candidate ends with
    // exit code 2 and its reasons in compare-result.json, before any window.
    let lossy: Vec<String> = args.iter().map(|a| a.to_string_lossy().into()).collect();
    // A render (R-T1d) runs before any handoff, settings load or companion
    // write, and never returns.
    if let Some(parsed) = render::parse(&lossy) {
        render::run(config.as_deref(), parsed);
    }
    let (args, compare) = match compare::parse(&lossy) {
        None => (args, Vec::new()),
        Some(parsed) => {
            let (file, candidates) = compare::check_or_exit(config.as_deref(), parsed);
            (file.into_iter().map(Into::into).collect(), candidates)
        }
    };
    // Absolute, because a running window may open them from another folder.
    let paths: Vec<PathBuf> = args
        .into_iter()
        .map(|a| std::path::absolute(&a).unwrap_or_else(|_| PathBuf::from(a)))
        .collect();
    // Single instance (R-F8): a running window takes the paths and this process
    // ends; otherwise this one becomes the running window. Test and capture runs
    // (R-E9) open behind other windows and never talk to a running instance.
    let background = instance::background();
    let message = instance::Message {
        paths: paths.clone(),
        compare: compare.clone(),
    };
    // Port and lock are this machine's state, not settings (review 04 N10).
    let state = settings::state_dir();
    let server = match instance::join_or_listen(state.as_deref(), &message, background) {
        instance::Join::HandedOff => return Ok(()),
        instance::Join::Run(server) => server,
    };
    let token = server.as_ref().map(|s| s.token.clone());
    // Setup is offered on a first start: no settings file yet (R-N1a).
    let had_file = config
        .as_deref()
        .is_none_or(|d| d.join("settings.json").exists());
    let (runtime, settings) = config::runtime::Runtime::load();
    let capture_ui = std::env::var_os("EZ_MD_CAPTURE").and(std::env::var("EZ_MD_CAPTURE_UI").ok());
    let setup = onboarding::should_show(had_file, &settings, background, capture_ui.as_deref());
    runtime.write_companions();
    let st = settings.startup;

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("ez-md")
        .with_app_id("ez-md")
        .with_decorations(false)
        .with_inner_size([st.width, st.height])
        .with_min_inner_size([st.min_width, st.min_height])
        .with_drag_and_drop(true);
    if let Some(w) = settings.window.filter(|w| w.w >= 200.0 && w.h >= 120.0) {
        viewport = viewport
            .with_position([w.x, w.y])
            .with_inner_size([w.w, w.h])
            .with_maximized(w.maximized);
    }
    if background {
        viewport = viewport
            .with_active(false)
            .with_taskbar(false)
            .with_maximized(false)
            .with_position([-6000.0, -6000.0]);
    }
    if let Some(icon) = icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        "ez-md",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::EzApp::new(
                cc,
                (runtime, settings),
                paths,
                started,
                server,
                compare,
                setup,
            )))
        }),
    );
    if let (Some(dir), Some(token)) = (&state, &token) {
        instance::release(dir, token);
    }
    result
}
