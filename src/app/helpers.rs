use crate::models::Solve;
use crate::preferences::Preferences;
use crate::timer;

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
    ScrambleGenerator,
    Tools,
    Settings,
    TimerLayout,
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
    format!("{:04}-{:02}-{:02}", date.get_full_year(), date.get_month() + 1, date.get_date())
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
        Some(milliseconds) => {
            format!("{}{}", timer::format_precise_time_ms(milliseconds), solve.penalty.label())
        }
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
        "midnight" => [
            "#080f1c", "#101d30", "#edf5ff", "#91a6c2", "#78baff", "#263b57", "#ffffff", "#c8e4ff",
            "#0c1728", "#78baff", "#07111f", "#1b304a", "#73d6ae", "#ffd27a", "#ff8295",
        ],
        "forest" => [
            "#07140f", "#10251b", "#effaf2", "#9ab7a4", "#82d6a0", "#294b38", "#f3fff5", "#c2edce",
            "#0b1c14", "#82d6a0", "#07140f", "#1b3929", "#82d6a0", "#e8c76e", "#ff8b82",
        ],
        "rose" => [
            "#1b0d16", "#2b1724", "#fff0f6", "#c5a2b2", "#ff91bd", "#563044", "#fff4f8", "#ffd0e2",
            "#24121d", "#ff91bd", "#210d18", "#402337", "#8bd8b0", "#f5c878", "#ff8295",
        ],
        "amber" => [
            "#1b1308", "#2a1e10", "#fff5e5", "#c4ad8d", "#ffc36b", "#554027", "#fff3dd", "#ffe0a8",
            "#24190c", "#ffc36b", "#1d1308", "#44301a", "#91d2a2", "#ffc36b", "#ff8878",
        ],
        "graphite" => [
            "#17191d", "#22262c", "#f3f5f7", "#a4abb5", "#c4ccd6", "#3a414b", "#ffffff", "#d8dee8",
            "#1d2026", "#c4ccd6", "#17191d", "#303640", "#83c7a2", "#e4c27b", "#f08b8b",
        ],
        "mint" => [
            "#eaf7f2", "#ffffff", "#183b32", "#66877d", "#23866b", "#c6e4d9", "#183b32", "#2d6e5b",
            "#e0f1ea", "#23866b", "#ffffff", "#d0ebe0", "#23845c", "#a27622", "#bd4d5a",
        ],
        "sand" => [
            "#f6f0e5", "#fffaf1", "#3b3024", "#817362", "#9a7041", "#e4d7c2", "#3b3024", "#725536",
            "#efe6d8", "#9a7041", "#fffaf1", "#eadcc7", "#4c875f", "#a27622", "#b94c43",
        ],
        "dark" => [
            "#101010", "#1b1b1b", "#f5f5f5", "#a0a0a0", "#f5f5f5", "#353535", "#ffffff", "#f5f5f5",
            "#181818", "#ffffff", "#111111", "#2c2c2c", "#77c99b", "#f1c76e", "#ff7777",
        ],
        "ocean" => [
            "#eef6fa", "#ffffff", "#15364a", "#5e7788", "#176b91", "#cadde7", "#15364a", "#23495e",
            "#e5f2f7", "#176b91", "#ffffff", "#d6ebf4", "#2f7d55", "#9a6700", "#c23a3a",
        ],
        "violet" => [
            "#f5f1fa", "#ffffff", "#2b203d", "#776b89", "#7452a5", "#ddd2ec", "#2b203d", "#4a3668",
            "#ede6f6", "#7452a5", "#ffffff", "#e8ddf5", "#2f7d55", "#9a6700", "#c23a3a",
        ],
        _ => [
            "#000000", "#111111", "#ffffff", "#aaaaaa", "#ffffff", "#333333", "#ffffff", "#ffffff",
            "#111111", "#ffffff", "#000000", "#292929", "#77c99b", "#f1c76e", "#ff7777",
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
    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}
