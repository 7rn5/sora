use crate::models::{SavedAlgorithm, SavedScramble};
use crate::preferences::Preferences;
use serde::{Deserialize, Serialize};
use super::{CompactPreferences, CompactSavedAlgorithm, CompactSavedScramble, STORAGE_FORMAT_VERSION};

#[derive(Serialize, Deserialize)]
struct LegacyCompactPreferences<P> {
    version: u8,
    preferences: P,
    saved_scrambles: Vec<CompactSavedScramble>,
    saved_algorithms: Vec<CompactSavedAlgorithm>,
}

#[derive(Clone, Serialize, Deserialize)]
struct LegacyPreferencesWithScale {
    background_color: String,
    surface_color: String,
    text_color: String,
    muted_color: String,
    accent_color: String,
    border_color: String,
    timer_color: String,
    scramble_color: String,
    timer_surface_color: String,
    button_color: String,
    button_text_color: String,
    selection_color: String,
    success_color: String,
    warning_color: String,
    danger_color: String,
    inspection_enabled: bool,
    inspection_vibration_enabled: bool,
    metronome_vibration_enabled: bool,
    metronome_bpm: u16,
    compact_mode: bool,
    show_scramble_diagram: bool,
    timer_background: Option<String>,
    image_orientation: String,
    sessions: Vec<crate::models::Session>,
    saved_scrambles: Vec<SavedScramble>,
    saved_algorithms: Vec<SavedAlgorithm>,
    active_session_id: String,
    active_puzzle_key: String,
    target_single_ms: Option<u64>,
    target_ao5_ms: Option<u64>,
    daily_solve_goal: u32,
    ui_font: String,
    timer_font: String,
    heading_font: String,
    scramble_font_scale: u8,
    timer_layout: crate::preferences::TimerLayout,
}

#[derive(Clone, Serialize, Deserialize)]
struct LegacyPreferencesWithoutScale {
    background_color: String,
    surface_color: String,
    text_color: String,
    muted_color: String,
    accent_color: String,
    border_color: String,
    timer_color: String,
    scramble_color: String,
    timer_surface_color: String,
    button_color: String,
    button_text_color: String,
    selection_color: String,
    success_color: String,
    warning_color: String,
    danger_color: String,
    inspection_enabled: bool,
    inspection_vibration_enabled: bool,
    metronome_vibration_enabled: bool,
    metronome_bpm: u16,
    compact_mode: bool,
    show_scramble_diagram: bool,
    timer_background: Option<String>,
    image_orientation: String,
    sessions: Vec<crate::models::Session>,
    saved_scrambles: Vec<SavedScramble>,
    saved_algorithms: Vec<SavedAlgorithm>,
    active_session_id: String,
    active_puzzle_key: String,
    target_single_ms: Option<u64>,
    target_ao5_ms: Option<u64>,
    daily_solve_goal: u32,
    ui_font: String,
    timer_font: String,
    heading_font: String,
    timer_layout: crate::preferences::TimerLayout,
}

#[derive(Clone, Serialize, Deserialize)]
struct LegacyPreferencesBeforeTimerLayout {
    background_color: String,
    surface_color: String,
    text_color: String,
    muted_color: String,
    accent_color: String,
    border_color: String,
    timer_color: String,
    scramble_color: String,
    timer_surface_color: String,
    button_color: String,
    button_text_color: String,
    selection_color: String,
    success_color: String,
    warning_color: String,
    danger_color: String,
    inspection_enabled: bool,
    inspection_vibration_enabled: bool,
    metronome_vibration_enabled: bool,
    metronome_bpm: u16,
    compact_mode: bool,
    show_scramble_diagram: bool,
    timer_background: Option<String>,
    image_orientation: String,
    sessions: Vec<crate::models::Session>,
    saved_scrambles: Vec<SavedScramble>,
    saved_algorithms: Vec<SavedAlgorithm>,
    active_session_id: String,
    active_puzzle_key: String,
    target_single_ms: Option<u64>,
    target_ao5_ms: Option<u64>,
    daily_solve_goal: u32,
    ui_font: String,
    timer_font: String,
    heading_font: String,
}

fn restore_legacy_preferences<P: Serialize>(
    legacy: LegacyCompactPreferences<P>,
) -> Result<Preferences, String> {
    if legacy.version != STORAGE_FORMAT_VERSION {
        return Err(format!("未対応の旧設定保存形式です: {}", legacy.version));
    }
    let mut preferences: Preferences = serde_json::from_value(
        serde_json::to_value(legacy.preferences)
            .map_err(|error| format!("旧設定を変換できません: {error}"))?,
    )
    .map_err(|error| format!("旧設定を現在の形式へ変換できません: {error}"))?;
    preferences.saved_scrambles = legacy
        .saved_scrambles
        .into_iter()
        .map(SavedScramble::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    preferences.saved_algorithms = legacy
        .saved_algorithms
        .into_iter()
        .map(SavedAlgorithm::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    preferences.validate_for_storage()?;
    Ok(preferences)
}

pub(super) fn decode(bytes: &[u8]) -> Result<Preferences, String> {
    if let Ok(value) = postcard::from_bytes::<CompactPreferences>(bytes) {
        if value.version == STORAGE_FORMAT_VERSION {
            let mut preferences = value.preferences;
            preferences.saved_scrambles = value.saved_scrambles.into_iter()
                .map(SavedScramble::try_from).collect::<Result<Vec<_>, _>>()?;
            preferences.saved_algorithms = value.saved_algorithms.into_iter()
                .map(SavedAlgorithm::try_from).collect::<Result<Vec<_>, _>>()?;
            if preferences.validate_for_storage().is_ok() {
                return Ok(preferences);
            }
        }
    }
    if let Ok(value) = postcard::from_bytes::<LegacyCompactPreferences<LegacyPreferencesWithScale>>(bytes) {
        if let Ok(preferences) = restore_legacy_preferences(value) {
            return Ok(preferences);
        }
    }
    if let Ok(value) = postcard::from_bytes::<LegacyCompactPreferences<LegacyPreferencesWithoutScale>>(bytes) {
        if let Ok(preferences) = restore_legacy_preferences(value) {
            return Ok(preferences);
        }
    }
    if let Ok(value) = postcard::from_bytes::<LegacyCompactPreferences<LegacyPreferencesBeforeTimerLayout>>(bytes) {
        if let Ok(preferences) = restore_legacy_preferences(value) {
            return Ok(preferences);
        }
    }
    Err("既知の旧Postcard設定形式に一致しません".to_string())
}

