use crate::models::Solve;

const SOLVES_KEY: &str = "sora.solves.v1";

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
