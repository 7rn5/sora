use crate::compact_scramble;
use crate::models::{Penalty, Solve};
use crate::preferences::Preferences;
use serde::{Deserialize, Serialize};

const SOLVES_KEY: &str = "sora.solves.v1";
const PREFERENCES_KEY: &str = "sora.preferences.v1";
const SOLVES_POSTCARD_KEY: &str = "sora.solves.postcard.v1";
const PREFERENCES_POSTCARD_KEY: &str = "sora.preferences.postcard.v1";
const STORAGE_FORMAT_VERSION: u8 = 1;

#[derive(Serialize, Deserialize)]
struct CompactSolve {
    id: u64,
    time_ms: u64,
    scramble: Vec<u8>,
    puzzle_key: String,
    session_id: String,
    comment: String,
    penalty: Penalty,
    timestamp_ms: u64,
    split_times_ms: Vec<u64>,
}

#[derive(Serialize, Deserialize)]
struct CompactSolveHistory {
    version: u8,
    solves: Vec<CompactSolve>,
}

impl TryFrom<&Solve> for CompactSolve {
    type Error = String;

    fn try_from(solve: &Solve) -> Result<Self, Self::Error> {
        Ok(Self {
            id: solve.id,
            time_ms: solve.time_ms,
            scramble: compact_scramble::encode_scramble(&solve.scramble)?,
            puzzle_key: solve.puzzle_key.clone(),
            session_id: solve.session_id.clone(),
            comment: solve.comment.clone(),
            penalty: solve.penalty,
            timestamp_ms: solve.timestamp_ms,
            split_times_ms: solve.split_times_ms.clone(),
        })
    }
}

impl TryFrom<CompactSolve> for Solve {
    type Error = String;

    fn try_from(solve: CompactSolve) -> Result<Self, Self::Error> {
        Ok(Self {
            id: solve.id,
            time_ms: solve.time_ms,
            scramble: compact_scramble::decode_scramble(&solve.scramble)?,
            puzzle_key: solve.puzzle_key,
            session_id: solve.session_id,
            comment: solve.comment,
            penalty: solve.penalty,
            timestamp_ms: solve.timestamp_ms,
            split_times_ms: solve.split_times_ms,
        })
    }
}

fn browser_storage() -> Result<web_sys::Storage, String> {
    web_sys::window()
        .ok_or_else(|| "ブラウザーのウィンドウを取得できません。".to_string())?
        .local_storage()
        .map_err(|error| format!("LocalStorageにアクセスできません: {error:?}"))?
        .ok_or_else(|| "LocalStorageを利用できません。".to_string())
}

fn encode_base64(bytes: &[u8]) -> Result<String, String> {
    let binary = bytes.iter().map(|byte| char::from(*byte)).collect::<String>();
    web_sys::window()
        .ok_or_else(|| "ブラウザーのウィンドウを取得できません。".to_string())?
        .btoa(&binary)
        .map_err(|error| format!("バイナリデータを符号化できません: {error:?}"))
}

fn decode_base64(value: &str) -> Result<Vec<u8>, String> {
    let binary = web_sys::window()
        .ok_or_else(|| "ブラウザーのウィンドウを取得できません。".to_string())?
        .atob(value)
        .map_err(|error| format!("保存データのBase64が不正です: {error:?}"))?;
    Ok(binary.chars().map(|character| character as u8).collect())
}

fn load_postcard<T: for<'de> Deserialize<'de>>(key: &str) -> Result<Option<T>, String> {
    let storage = browser_storage()?;
    let Some(encoded) = storage.get_item(key)
        .map_err(|error| format!("保存データを読み込めません: {error:?}"))?
    else {
        return Ok(None);
    };
    let bytes = decode_base64(&encoded)?;
    postcard::from_bytes(&bytes)
        .map(Some)
        .map_err(|error| format!("Postcardデータを読み込めません: {error}"))
}

fn save_postcard<T: Serialize>(key: &str, value: &T) -> Result<(), String> {
    let bytes = postcard::to_allocvec(value)
        .map_err(|error| format!("Postcardデータを生成できません: {error}"))?;
    let encoded = encode_base64(&bytes)?;
    browser_storage()?
        .set_item(key, &encoded)
        .map_err(|error| format!("Postcardデータを保存できません: {error:?}"))
}

fn log_storage_error(message: &str, error: &str) {
    web_sys::console::error_1(&format!("sora: {message}: {error}").into());
}

pub fn load_solves() -> Vec<Solve> {
    match load_postcard::<CompactSolveHistory>(SOLVES_POSTCARD_KEY) {
        Ok(Some(history)) if history.version == STORAGE_FORMAT_VERSION => {
            let mut solves = Vec::with_capacity(history.solves.len());
            for compact in history.solves {
                match Solve::try_from(compact) {
                    Ok(solve) => solves.push(solve),
                    Err(error) => {
                        log_storage_error("solve履歴の復元に失敗しました", &error);
                        return Vec::new();
                    }
                }
            }
            return solves;
        }
        Ok(Some(history)) => log_storage_error(
            "未対応のsolve保存形式です",
            &format!("version={}", history.version),
        ),
        Ok(None) => {}
        Err(error) => log_storage_error("Postcard履歴を読み込めません", &error),
    }

    let legacy = browser_storage()
        .and_then(|storage| storage.get_item(SOLVES_KEY)
            .map_err(|error| format!("旧履歴を読み込めません: {error:?}")))
        .ok()
        .flatten()
        .and_then(|raw| match serde_json::from_str::<Vec<Solve>>(&raw) {
            Ok(solves) => Some(solves),
            Err(error) => {
                log_storage_error("旧JSON履歴を読み込めません", &error.to_string());
                None
            }
        })
        .unwrap_or_default();

    if let Err(error) = save_solves(&legacy) {
        log_storage_error("旧JSON履歴のPostcard移行に失敗しました", &error);
    } else if let Ok(storage) = browser_storage() {
        let _ = storage.remove_item(SOLVES_KEY);
    }
    legacy
}

pub fn save_solves(solves: &[Solve]) -> Result<(), String> {
    let compact_solves = solves.iter()
        .map(CompactSolve::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    save_postcard(SOLVES_POSTCARD_KEY, &CompactSolveHistory {
        version: STORAGE_FORMAT_VERSION,
        solves: compact_solves,
    })
}

pub fn load_preferences() -> Preferences {
    match load_postcard::<Preferences>(PREFERENCES_POSTCARD_KEY) {
        Ok(Some(preferences)) => return preferences,
        Ok(None) => {}
        Err(error) => log_storage_error("Postcard設定を読み込めません", &error),
    }

    let mut preferences = browser_storage()
        .and_then(|storage| storage.get_item(PREFERENCES_KEY)
            .map_err(|error| format!("旧設定を読み込めません: {error:?}")))
        .ok()
        .flatten()
        .and_then(|raw| match serde_json::from_str::<Preferences>(&raw) {
            Ok(preferences) => Some(preferences),
            Err(error) => {
                log_storage_error("旧JSON設定を読み込めません", &error.to_string());
                None
            }
        })
        .unwrap_or_default();

    if preferences.migrate_legacy_light_palette() {
        web_sys::console::info_1(&"sora: legacy palette migrated".into());
    }

    if let Err(error) = save_preferences(&preferences) {
        log_storage_error("旧JSON設定のPostcard移行に失敗しました", &error);
    } else if let Ok(storage) = browser_storage() {
        let _ = storage.remove_item(PREFERENCES_KEY);
    }
    preferences
}

pub fn save_preferences(preferences: &Preferences) -> Result<(), String> {
    save_postcard(PREFERENCES_POSTCARD_KEY, preferences)
}
