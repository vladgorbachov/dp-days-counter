#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod dates;
mod storage;
mod updater;

use chrono::{Datelike, NaiveDate, Utc};
use dates::Cell;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use storage::{AppSettings, DpDays, Paths};

slint::include_modules!();

struct AppState {
    paths: Paths,
    days: DpDays,
    settings: AppSettings,
    year: i32,
    month: u32,
    start: Option<NaiveDate>,
    end: Option<NaiveDate>,
    ctrl_anchor: Option<NaiveDate>,
    selected_key: Option<String>,
    picker_kind: PickerKind,
    picker_year: i32,
    picker_month: u32,
    toast_generation: u64,
    pending_url: Option<String>,
    pending_sha256: Option<String>,
    pending_installer: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PickerKind {
    Start,
    End,
}

fn main() -> Result<(), slint::PlatformError> {
    let paths = storage::user_data_paths().unwrap_or_else(|err| {
        eprintln!("userData: {err}");
        let fallback = std::env::temp_dir().join("dp-days-counter");
        let _ = std::fs::create_dir_all(&fallback);
        Paths {
            dp_days: fallback.join("dp_days.json"),
            settings: fallback.join("settings.json"),
            dir: fallback,
        }
    });

    let days = storage::load_dp_days(&paths.dp_days).unwrap_or_else(|err| {
        eprintln!("{err}");
        DpDays::new()
    });
    let settings = storage::load_settings(&paths.settings);
    let today = dates::today();

    let ui = AppWindow::new()?;
    place_window(&ui);
    let state = Arc::new(Mutex::new(AppState {
        paths,
        days,
        settings: settings.clone(),
        year: today.year(),
        month: today.month(),
        start: None,
        end: None,
        ctrl_anchor: None,
        selected_key: None,
        picker_kind: PickerKind::Start,
        picker_year: today.year(),
        picker_month: today.month(),
        toast_generation: 0,
        pending_url: None,
        pending_sha256: None,
        pending_installer: None,
    }));

    ui.set_dark(settings.theme == "dark");
    ui.set_auto_check(settings.auto_update_check != Some(false));
    ui.set_settings_note(SharedString::from(format!(
        "{}. Data stays local.",
        updater::APP_VERSION
    )));
    refresh(&ui, &state);

    bind_callbacks(&ui, &state);
    schedule_auto_check(&ui, &state);

    ui.run()
}

fn bind_callbacks(ui: &AppWindow, state: &Arc<Mutex<AppState>>) {
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_prev_month(move || {
            if let Some(ui) = ui_weak.upgrade() {
                shift_view(&ui, &state, -1);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_next_month(move || {
            if let Some(ui) = ui_weak.upgrade() {
                shift_view(&ui, &state, 1);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_go_today(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let today = dates::today();
                {
                    let mut s = state.lock().unwrap();
                    s.year = today.year();
                    s.month = today.month();
                }
                refresh(&ui, &state);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_day_clicked(move |key| {
            if let Some(ui) = ui_weak.upgrade() {
                open_hours(&ui, &state, key.as_str());
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_save_hours(move || {
            if let Some(ui) = ui_weak.upgrade() {
                save_hours(&ui, &state);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_cancel_hours(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_hours_open(false);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_bump_hours(move |delta| {
            if let Some(ui) = ui_weak.upgrade() {
                let next = (ui.get_hours_draft() + delta).clamp(0, storage::MAX_DP_HOURS_PER_DAY);
                ui.set_hours_draft(next);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_open_start_picker(move || {
            if let Some(ui) = ui_weak.upgrade() {
                open_picker(&ui, &state, PickerKind::Start);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_open_end_picker(move || {
            if let Some(ui) = ui_weak.upgrade() {
                open_picker(&ui, &state, PickerKind::End);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_picker_day_clicked(move |key| {
            if let Some(ui) = ui_weak.upgrade() {
                pick_date(&ui, &state, key.as_str());
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_picker_prev(move || {
            if let Some(ui) = ui_weak.upgrade() {
                shift_picker(&ui, &state, -1);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_picker_next(move || {
            if let Some(ui) = ui_weak.upgrade() {
                shift_picker(&ui, &state, 1);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_clear_start(move || {
            if let Some(ui) = ui_weak.upgrade() {
                state.lock().unwrap().start = None;
                refresh(&ui, &state);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_clear_end(move || {
            if let Some(ui) = ui_weak.upgrade() {
                state.lock().unwrap().end = None;
                refresh(&ui, &state);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_toggle_theme(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let next = if ui.get_dark() { "light" } else { "dark" };
                set_theme(&ui, &state, next);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_backup(move || {
            if let Some(ui) = ui_weak.upgrade() {
                run_backup(&ui, &state);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_restore(move || {
            if let Some(ui) = ui_weak.upgrade() {
                run_restore(&ui, &state);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_open_settings(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_hours_open(false);
                ui.set_picker_open(false);
                ui.set_settings_open(true);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_close_settings(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_settings_open(false);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_toggle_auto_check(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let on = {
                    let mut s = state.lock().unwrap();
                    let currently_on = s.settings.auto_update_check != Some(false);
                    s.settings.auto_update_check = Some(!currently_on);
                    if let Err(err) = storage::save_settings(&s.paths.settings, &s.settings) {
                        eprintln!("{err}");
                    }
                    !currently_on
                };
                ui.set_auto_check(on);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_check_now(move || {
            if let Some(ui) = ui_weak.upgrade() {
                start_update_check(&ui, &state, true);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_download_update(move || {
            if let Some(ui) = ui_weak.upgrade() {
                start_download_or_install(&ui, &state);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_request_minimize(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.window().set_minimized(true);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        ui.on_request_maximize(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let win = ui.window();
                win.set_maximized(!win.is_maximized());
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_day_ctrl_clicked(move |key| {
            if let Some(ui) = ui_weak.upgrade() {
                ctrl_pick(&ui, &state, key.as_str());
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_period_selected(move |i| {
            if let Some(ui) = ui_weak.upgrade() {
                select_period(&ui, &state, i as usize);
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let state = state.clone();
        ui.on_period_removed(move |i| {
            if let Some(ui) = ui_weak.upgrade() {
                remove_period(&ui, &state, i as usize);
            }
        });
    }
    ui.on_request_close(|| {
        let _ = slint::quit_event_loop();
    });
}

fn shift_view(ui: &AppWindow, state: &Arc<Mutex<AppState>>, delta: i32) {
    {
        let mut s = state.lock().unwrap();
        let (y, m) = dates::shift_month(s.year, s.month, delta);
        s.year = y;
        s.month = m;
    }
    refresh(ui, state);
}

fn shift_picker(ui: &AppWindow, state: &Arc<Mutex<AppState>>, delta: i32) {
    {
        let mut s = state.lock().unwrap();
        let (y, m) = dates::shift_month(s.picker_year, s.picker_month, delta);
        s.picker_year = y;
        s.picker_month = m;
    }
    refresh_picker(ui, state);
}

fn open_hours(ui: &AppWindow, state: &Arc<Mutex<AppState>>, key: &str) {
    if key.is_empty() {
        return;
    }
    let Some(date) = dates::parse_key(key) else {
        return;
    };
    let hours = state.lock().unwrap().days.get(key).copied().unwrap_or(0);
    state.lock().unwrap().selected_key = Some(key.to_string());
    ui.set_settings_open(false);
    ui.set_picker_open(false);
    ui.set_hours_date_label(SharedString::from(format!(
        "{}, {}",
        dates::weekday_long(date),
        dates::display_date(date)
    )));
    ui.set_hours_draft(hours);
    ui.set_hours_open(true);
}

fn save_hours(ui: &AppWindow, state: &Arc<Mutex<AppState>>) {
    let draft = ui.get_hours_draft();
    let key = state.lock().unwrap().selected_key.clone();
    let Some(key) = key else {
        return;
    };
    match storage::validate_hours_input(draft) {
        Ok(Some(hours)) => {
            state.lock().unwrap().days.insert(key, hours);
        }
        Ok(None) => {
            state.lock().unwrap().days.remove(&key);
        }
        Err(msg) => {
            show_toast(ui, state, &msg);
            return;
        }
    }
    persist_days(ui, state);
    ui.set_hours_open(false);
    refresh(ui, state);
}

fn open_picker(ui: &AppWindow, state: &Arc<Mutex<AppState>>, kind: PickerKind) {
    {
        let mut s = state.lock().unwrap();
        s.picker_kind = kind;
        let seed = match kind {
            PickerKind::Start => s.start.unwrap_or_else(dates::today),
            PickerKind::End => s.end.unwrap_or_else(dates::today),
        };
        s.picker_year = seed.year();
        s.picker_month = seed.month();
    }
    ui.set_hours_open(false);
    ui.set_settings_open(false);
    ui.set_picker_title(SharedString::from(match kind {
        PickerKind::Start => "Start",
        PickerKind::End => "End",
    }));
    refresh_picker(ui, state);
    ui.set_picker_open(true);
}

fn pick_date(ui: &AppWindow, state: &Arc<Mutex<AppState>>, key: &str) {
    let Some(date) = dates::parse_key(key) else {
        return;
    };
    let swapped = {
        let mut s = state.lock().unwrap();
        match s.picker_kind {
            PickerKind::Start => s.start = Some(date),
            PickerKind::End => s.end = Some(date),
        }
        if let (Some(a), Some(b)) = (s.start, s.end) {
            if a > b {
                s.start = Some(b);
                s.end = Some(a);
                true
            } else {
                false
            }
        } else {
            false
        }
    };
    ui.set_picker_open(false);
    record_period(state);
    refresh(ui, state);
    if swapped {
        show_toast(ui, state, "Start date was after end date — range swapped.");
    }
}

fn set_theme(ui: &AppWindow, state: &Arc<Mutex<AppState>>, theme: &str) {
    ui.set_dark(theme == "dark");
    let mut s = state.lock().unwrap();
    s.settings.theme = theme.to_string();
    if let Err(err) = storage::save_settings(&s.paths.settings, &s.settings) {
        eprintln!("{err}");
    }
}

fn persist_days(ui: &AppWindow, state: &Arc<Mutex<AppState>>) {
    let s = state.lock().unwrap();
    if let Err(err) = storage::save_dp_days(&s.paths.dp_days, &s.days) {
        drop(s);
        show_toast(ui, state, &format!("Could not save: {err}"));
    }
}

fn run_backup(ui: &AppWindow, state: &Arc<Mutex<AppState>>) {
    let (days, settings) = {
        let s = state.lock().unwrap();
        (s.days.clone(), s.settings.clone())
    };
    let stamp = Utc::now().format("%Y%m%d").to_string();
    let Some(path) = rfd::FileDialog::new()
        .add_filter("JSON", &["json"])
        .set_file_name(&format!("dp-days-backup-{stamp}.json"))
        .save_file()
    else {
        return;
    };
    let bundle = serde_json::json!({
        "dp_days": days,
        "settings": settings,
    });
    match serde_json::to_string_pretty(&bundle) {
        Ok(body) => match std::fs::write(&path, body) {
            Ok(()) => show_toast(ui, state, "Backup saved."),
            Err(err) => show_toast(ui, state, &format!("Backup failed: {err}")),
        },
        Err(err) => show_toast(ui, state, &format!("Backup failed: {err}")),
    }
}

fn run_restore(ui: &AppWindow, state: &Arc<Mutex<AppState>>) {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("JSON", &["json"])
        .pick_file()
    else {
        return;
    };
    let raw = match std::fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(err) => {
            show_toast(ui, state, &format!("Restore failed: {err}"));
            return;
        }
    };
    match storage::parse_backup(&raw) {
        Ok((days, settings_opt)) => {
            {
                let mut s = state.lock().unwrap();
                s.days = days;
                if let Some(settings) = settings_opt {
                    s.settings = settings;
                }
                if let Err(err) = storage::save_dp_days(&s.paths.dp_days, &s.days) {
                    drop(s);
                    show_toast(ui, state, &format!("Restore failed: {err}"));
                    return;
                }
                let _ = storage::save_settings(&s.paths.settings, &s.settings);
            }
            let theme = state.lock().unwrap().settings.theme.clone();
            ui.set_dark(theme == "dark");
            ui.set_auto_check(state.lock().unwrap().settings.auto_update_check != Some(false));
            refresh(ui, state);
            show_toast(ui, state, "Restore complete.");
        }
        Err(err) => show_toast(ui, state, &err),
    }
}

fn schedule_auto_check(ui: &AppWindow, state: &Arc<Mutex<AppState>>) {
    let settings = state.lock().unwrap().settings.clone();
    let due = storage::should_auto_check(&settings, 7);
    if !due {
        return;
    }
    let ui_weak = ui.as_weak();
    let state = state.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(8));
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_weak.upgrade() {
                start_update_check(&ui, &state, false);
            }
        });
    });
}

fn start_update_check(ui: &AppWindow, state: &Arc<Mutex<AppState>>, manual: bool) {
    if manual {
        ui.set_settings_note(SharedString::from("Checking GitHub…"));
        ui.set_settings_open(true);
        ui.set_update_action(SharedString::from(""));
    }
    stamp_last_check(state);
    let ui_weak = ui.as_weak();
    let state = state.clone();
    thread::spawn(move || {
        let result = updater::check_for_updates();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_weak.upgrade() {
                apply_update_result(&ui, &state, result, manual);
            }
        });
    });
}

fn stamp_last_check(state: &Arc<Mutex<AppState>>) {
    let mut s = state.lock().unwrap();
    s.settings.last_update_check = Some(Utc::now().to_rfc3339());
    if let Err(err) = storage::save_settings(&s.paths.settings, &s.settings) {
        eprintln!("lastUpdateCheck: {err}");
    }
}

fn apply_update_result(
    ui: &AppWindow,
    state: &Arc<Mutex<AppState>>,
    result: updater::CheckResult,
    manual: bool,
) {
    {
        let mut s = state.lock().unwrap();
        s.pending_url = result.download_url.clone().or(result.html_url.clone());
        s.pending_sha256 = result.sha256.clone();
        s.pending_installer = None;
    }
    match result.status {
        updater::UpdateStatus::Available => {
            let latest = result.latest.as_deref().unwrap_or("?");
            ui.set_settings_note(SharedString::from(format!(
                "{latest} available. Data stays local."
            )));
            ui.set_update_action(SharedString::from("DOWNLOAD"));
            ui.set_settings_open(true);
            if manual {
                show_toast(ui, state, &result.message);
            }
        }
        updater::UpdateStatus::NotAvailable => {
            ui.set_settings_note(SharedString::from(format!(
                "{}. Data stays local.",
                updater::APP_VERSION
            )));
            ui.set_update_action(SharedString::from(""));
            if manual {
                show_toast(ui, state, &result.message);
            }
        }
        updater::UpdateStatus::Error => {
            eprintln!("update check: {}", result.message);
            if manual {
                ui.set_settings_note(SharedString::from(result.message.clone()));
                ui.set_update_action(SharedString::from(""));
                show_toast(ui, state, &result.message);
            }
        }
    }
}

fn start_download_or_install(ui: &AppWindow, state: &Arc<Mutex<AppState>>) {
    let installer = state.lock().unwrap().pending_installer.clone();
    if let Some(path) = installer {
        match updater::run_installer(&path) {
            Ok(()) => {
                let _ = slint::quit_event_loop();
            }
            Err(err) => show_toast(ui, state, &err),
        }
        return;
    }

    let url = state.lock().unwrap().pending_url.clone();
    let sha = state.lock().unwrap().pending_sha256.clone();
    let Some(url) = url else {
        show_toast(ui, state, "No update URL.");
        return;
    };

    if !updater::is_installer_url(&url) {
        if let Err(err) = updater::open_release(&url) {
            show_toast(ui, state, &err);
        } else {
            show_toast(ui, state, "Opened the GitHub release in the browser.");
        }
        return;
    }

    ui.set_settings_note(SharedString::from("Downloading…"));
    let ui_weak = ui.as_weak();
    let state = state.clone();
    thread::spawn(move || {
        let result = updater::download_installer(&url, sha.as_deref());
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_weak.upgrade() {
                match result {
                    Ok(path) => {
                        state.lock().unwrap().pending_installer = Some(path);
                        ui.set_settings_note(SharedString::from(
                            "Ready to install. Data stays local.",
                        ));
                        ui.set_update_action(SharedString::from("INSTALL"));
                        show_toast(&ui, &state, "Download complete.");
                    }
                    Err(err) => {
                        ui.set_settings_note(SharedString::from(err.clone()));
                        show_toast(&ui, &state, &err);
                    }
                }
            }
        });
    });
}

fn refresh(ui: &AppWindow, state: &Arc<Mutex<AppState>>) {
    let s = state.lock().unwrap();
    let today = dates::today();
    let cells = dates::month_grid(s.year, s.month, today, &s.days);
    ui.set_days(to_model(&cells, s.start, s.end));
    ui.set_periods(periods_model(&s));
    ui.set_month_title(SharedString::from(dates::month_name(s.month)));
    ui.set_year_label(SharedString::from(s.year.to_string()));
    ui.set_start_label(SharedString::from(
        s.start.map(dates::display_date).unwrap_or_default(),
    ));
    ui.set_end_label(SharedString::from(
        s.end.map(dates::display_date).unwrap_or_default(),
    ));
    let (month_hours, month_days) = dates::month_totals(s.year, s.month, &s.days);
    ui.set_month_hours(SharedString::from(month_hours.to_string()));
    ui.set_month_days(SharedString::from(month_days.to_string()));
    if let (Some(start), Some(end)) = (s.start, s.end) {
        let (days, hours) = dates::range_totals(start, end, &s.days);
        ui.set_period_days(SharedString::from(days.to_string()));
        ui.set_period_hours(SharedString::from(hours.to_string()));
    } else {
        ui.set_period_days(SharedString::from("0"));
        ui.set_period_hours(SharedString::from("0"));
    }
}

fn refresh_picker(ui: &AppWindow, state: &Arc<Mutex<AppState>>) {
    let s = state.lock().unwrap();
    let cells = dates::month_grid(s.picker_year, s.picker_month, dates::today(), &s.days);
    ui.set_picker_days(to_model(&cells, s.start, s.end));
    ui.set_picker_month_title(SharedString::from(format!(
        "{} {}",
        dates::month_name(s.picker_month),
        s.picker_year
    )));
}

fn to_model(cells: &[Cell], start: Option<NaiveDate>, end: Option<NaiveDate>) -> ModelRc<DayCell> {
    let mapped: Vec<DayCell> = cells
        .iter()
        .map(|c| {
            let date = dates::parse_key(&c.key);
            let (in_range, edge) = match (date, start, end) {
                (Some(d), Some(a), Some(b)) => {
                    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                    (d >= lo && d <= hi, d == lo || d == hi)
                }
                (Some(d), Some(a), None) => (d == a, d == a),
                (Some(d), None, Some(b)) => (d == b, d == b),
                _ => (false, false),
            };
            DayCell {
                day: c.day,
                hours: c.hours,
                logged: c.logged,
                today: c.today,
                empty: c.empty,
                key: SharedString::from(c.key.as_str()),
                in_range,
                edge,
            }
        })
        .collect();
    ModelRc::new(VecModel::from(mapped))
}

fn show_toast(ui: &AppWindow, state: &Arc<Mutex<AppState>>, message: &str) {
    ui.set_toast_text(SharedString::from(message));
    ui.set_toast_visible(true);
    let generation = {
        let mut s = state.lock().unwrap();
        s.toast_generation += 1;
        s.toast_generation
    };
    let ui_weak = ui.as_weak();
    let state = state.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(3500));
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_weak.upgrade() {
                if state.lock().unwrap().toast_generation == generation {
                    ui.set_toast_visible(false);
                }
            }
        });
    });
}

#[cfg(windows)]
fn screen_size() -> (i32, i32) {
    extern "system" {
        fn GetSystemMetrics(index: i32) -> i32;
    }
    unsafe { (GetSystemMetrics(0), GetSystemMetrics(1)) }
}

#[cfg(not(windows))]
fn screen_size() -> (i32, i32) {
    (1920, 1080)
}

/// Default window: one third of the screen area, 16:9, centred.
fn place_window(ui: &AppWindow) {
    let (sw, sh) = screen_size();
    let (sw, sh) = if sw > 0 && sh > 0 { (sw, sh) } else { (1920, 1080) };
    let f = (1.0f64 / 3.0).sqrt();
    let w = ((sw as f64) * f).round() as u32;
    let h = ((sh as f64) * f).round() as u32;
    let x = (sw - w as i32) / 2;
    let y = (sh - h as i32) / 2;
    ui.window().set_size(slint::PhysicalSize::new(w, h));
    ui.window().set_position(slint::PhysicalPosition::new(x, y));
}

fn dmy(d: NaiveDate) -> String {
    format!("{:02}.{:02}.{}", d.day(), d.month(), d.year())
}

fn plural(n: i32, one: &str, many: &str) -> String {
    format!("{} {}", n, if n == 1 { one } else { many })
}

/// Saved periods, sorted by start date, with totals recomputed from the journal.
fn sorted_periods(s: &AppState) -> Vec<(NaiveDate, NaiveDate)> {
    let mut v: Vec<(NaiveDate, NaiveDate)> = s
        .settings
        .periods
        .iter()
        .filter_map(|p| Some((dates::parse_key(&p[0])?, dates::parse_key(&p[1])?)))
        .collect();
    v.sort();
    v
}

fn periods_model(s: &AppState) -> ModelRc<PeriodRow> {
    let rows: Vec<PeriodRow> = sorted_periods(s)
        .into_iter()
        .map(|(a, b)| {
            let (days, hours) = dates::range_totals(a, b, &s.days);
            PeriodRow {
                range: SharedString::from(format!("{} - {}", dmy(a), dmy(b))),
                days: SharedString::from(plural(days, "day", "days")),
                hours: SharedString::from(plural(hours, "hour", "hours")),
            }
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

/// Store the current start/end as a logbook entry (no duplicates).
fn record_period(state: &Arc<Mutex<AppState>>) {
    let mut s = state.lock().unwrap();
    let (Some(a), Some(b)) = (s.start, s.end) else {
        return;
    };
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    let pair = [dates::format_key(a), dates::format_key(b)];
    if !s.settings.periods.contains(&pair) {
        s.settings.periods.push(pair);
        if let Err(err) = storage::save_settings(&s.paths.settings, &s.settings) {
            eprintln!("{err}");
        }
    }
}

/// Ctrl+click: first click sets the start, second the end; the period is calculated and saved.
fn ctrl_pick(ui: &AppWindow, state: &Arc<Mutex<AppState>>, key: &str) {
    let Some(date) = dates::parse_key(key) else {
        return;
    };
    let done = {
        let mut s = state.lock().unwrap();
        match s.ctrl_anchor {
            None => {
                s.ctrl_anchor = Some(date);
                s.start = Some(date);
                s.end = None;
                false
            }
            Some(anchor) => {
                s.start = Some(anchor.min(date));
                s.end = Some(anchor.max(date));
                s.ctrl_anchor = None;
                true
            }
        }
    };
    if done {
        record_period(state);
    }
    refresh(ui, state);
}

fn select_period(ui: &AppWindow, state: &Arc<Mutex<AppState>>, index: usize) {
    {
        let mut s = state.lock().unwrap();
        let Some((a, b)) = sorted_periods(&s).get(index).copied() else {
            return;
        };
        s.start = Some(a);
        s.end = Some(b);
        s.ctrl_anchor = None;
        s.year = a.year();
        s.month = a.month();
    }
    refresh(ui, state);
}

fn remove_period(ui: &AppWindow, state: &Arc<Mutex<AppState>>, index: usize) {
    {
        let mut s = state.lock().unwrap();
        let Some((a, b)) = sorted_periods(&s).get(index).copied() else {
            return;
        };
        let pair = [dates::format_key(a), dates::format_key(b)];
        s.settings.periods.retain(|p| *p != pair);
        if let Err(err) = storage::save_settings(&s.paths.settings, &s.settings) {
            eprintln!("{err}");
        }
    }
    refresh(ui, state);
}
