use crate::models::{Penalty, Solve};
use crate::preferences::Preferences;
use crate::timer;
use leptos::prelude::*;

pub(super) const MAX_TIMER_PHASES: usize = crate::models::MAX_SOLVE_PHASES;

pub(super) const HISTORY_PAGE_SIZE: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Page {
    Timer,
    ScrambleInput,
    ScrambleLibrary,
    AlgorithmTrainer,
    Times,
    Sessions,
    Statistics,
    ScrambleApi,
    Tools,
    Settings,
}

pub(super) fn browser_now() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map(|performance| performance.now())
        .unwrap_or(0.0)
}

pub(super) fn wall_clock_ms() -> u64 {
    js_sys::Date::now().max(0.0) as u64
}

pub(super) fn local_day_index(timestamp_ms: u64) -> i64 {
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(timestamp_ms as f64));
    let local_timestamp = timestamp_ms as f64 - date.get_timezone_offset() * 60_000.0;
    (local_timestamp / 86_400_000.0).floor() as i64
}

pub(super) fn local_day_index_from_input(value: &str) -> Option<i64> {
    if value.is_empty() {
        return None;
    }
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_str(&format!("{value}T00:00:00")));
    let timestamp = date.get_time();
    timestamp.is_finite().then(|| local_day_index(timestamp.max(0.0) as u64))
}

pub(super) fn local_date_label(timestamp_ms: u64) -> String {
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(timestamp_ms as f64));
    format!(
        "{:04}-{:02}-{:02}",
        date.get_full_year(),
        date.get_month() + 1,
        date.get_date()
    )
}

pub(super) fn local_datetime_label(timestamp_ms: u64) -> String {
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(timestamp_ms as f64));
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        date.get_full_year(),
        date.get_month() + 1,
        date.get_date(),
        date.get_hours(),
        date.get_minutes()
    )
}

pub(super) fn solve_label(solve: &Solve) -> String {
    match solve.effective_time_ms() {
        Some(milliseconds) => format!(
            "{}{}",
            timer::format_time_ms(milliseconds),
            solve.penalty.label()
        ),
        None => "DNF".to_string(),
    }
}

pub(super) fn copy_text(text: &str) {
    if let Some(window) = web_sys::window() {
        let _ = window.navigator().clipboard().write_text(text);
    }
}

pub(super) fn apply_palette(current: &mut Preferences, preset: &str) {
    let colors: [&str; 15] = match preset {
        "dark" => [
            "#101010", "#1b1b1b", "#f5f5f5", "#a0a0a0", "#f5f5f5",
            "#353535", "#ffffff", "#f5f5f5", "#181818", "#ffffff",
            "#111111", "#2c2c2c", "#77c99b", "#f1c76e", "#ff7777",
        ],
        "ocean" => [
            "#eef6fa", "#ffffff", "#15364a", "#5e7788", "#176b91",
            "#cadde7", "#15364a", "#23495e", "#e5f2f7", "#176b91",
            "#ffffff", "#d6ebf4", "#2f7d55", "#9a6700", "#c23a3a",
        ],
        "violet" => [
            "#f5f1fa", "#ffffff", "#2b203d", "#776b89", "#7452a5",
            "#ddd2ec", "#2b203d", "#4a3668", "#ede6f6", "#7452a5",
            "#ffffff", "#e8ddf5", "#2f7d55", "#9a6700", "#c23a3a",
        ],
        _ => [
            "#000000", "#111111", "#ffffff", "#aaaaaa", "#ffffff",
            "#333333", "#ffffff", "#ffffff", "#111111", "#ffffff",
            "#000000", "#292929", "#77c99b", "#f1c76e", "#ff7777",
        ],
    };

    current.background_color = colors[0].to_string();
    current.surface_color = colors[1].to_string();
    current.text_color = colors[2].to_string();
    current.muted_color = colors[3].to_string();
    current.accent_color = colors[4].to_string();
    current.border_color = colors[5].to_string();
    current.timer_color = colors[6].to_string();
    current.scramble_color = colors[7].to_string();
    current.timer_surface_color = colors[8].to_string();
    current.button_color = colors[9].to_string();
    current.button_text_color = colors[10].to_string();
    current.selection_color = colors[11].to_string();
    current.success_color = colors[12].to_string();
    current.warning_color = colors[13].to_string();
    current.danger_color = colors[14].to_string();
}
pub(super) fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0_usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 { format!("{} {}", bytes, UNITS[unit]) } else { format!("{value:.1} {}", UNITS[unit]) }
}
