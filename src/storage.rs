use crate::models::Solve;
use crate::preferences::Preferences;

const SOLVES_KEY: &str = "sora.solves.v1";
const PREFERENCES_KEY: &str = "sora.preferences.v1";

pub fn load_solves() -> Vec<Solve> {
    let Some(window) = web_sys::window() else { return Vec::new(); };
    let Ok(Some(storage)) = window.local_storage() else { return Vec::new(); };
    let Ok(Some(raw)) = storage.get_item(SOLVES_KEY) else { return Vec::new(); };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_solves(solves: &[Solve]) -> Result<(), String> {
    let window = web_sys::window().ok_or_else(|| "Browser window is unavailable".to_string())?;
    let storage = window.local_storage()
        .map_err(|error| format!("Could not access local storage: {error:?}"))?
        .ok_or_else(|| "Local storage is unavailable".to_string())?;
    let serialized = serde_json::to_string(solves).map_err(|error| error.to_string())?;
    storage.set_item(SOLVES_KEY, &serialized)
        .map_err(|error| format!("Could not save solve history: {error:?}"))
}

pub fn load_preferences() -> Preferences {
    let Some(window) = web_sys::window() else { return Preferences::default(); };
    let Ok(Some(storage)) = window.local_storage() else { return Preferences::default(); };
    let Ok(Some(raw)) = storage.get_item(PREFERENCES_KEY) else { return Preferences::default(); };
    let mut preferences: Preferences = serde_json::from_str(&raw).unwrap_or_default();
    if preferences.migrate_legacy_light_palette() {
        if let Err(error) = save_preferences(&preferences) {
            web_sys::console::error_1(&format!("sora: theme migration could not be saved: {error}").into());
        }
    }
    preferences
}

pub fn save_preferences(preferences: &Preferences) -> Result<(), String> {
    let window = web_sys::window().ok_or_else(|| "ブラウザーのウィンドウを取得できません。".to_string())?;
    let storage = window.local_storage()
        .map_err(|error| format!("設定ストレージにアクセスできません: {error:?}"))?
        .ok_or_else(|| "設定ストレージを利用できません。".to_string())?;
    let serialized = serde_json::to_string(preferences).map_err(|error| error.to_string())?;
    storage.set_item(PREFERENCES_KEY, &serialized)
        .map_err(|error| format!("設定を保存できません: {error:?}"))
}
