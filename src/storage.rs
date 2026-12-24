use crate::compact_scramble;
use crate::models::{Penalty, SavedAlgorithm, SavedScramble, Solve};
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

#[derive(Serialize, Deserialize)]
struct CompactSavedScramble {
    id: String,
    name: String,
    puzzle_key: String,
    algorithm: Vec<u8>,
    created_at_ms: u64,
}

#[derive(Serialize, Deserialize)]
struct CompactSavedAlgorithm {
    id: String,
    name: String,
    category: String,
    puzzle_key: String,
    algorithm: Vec<u8>,
    notes: String,
    created_at_ms: u64,
    last_practiced_at_ms: Option<u64>,
    due_at_ms: u64,
    repetitions: u32,
    interval_days: u32,
    review_count: u32,
    again_count: u32,
    hard_count: u32,
    good_count: u32,
    easy_count: u32,
    practice_attempts: u32,
    practice_total_time_ms: u64,
    practice_best_time_ms: Option<u64>,
    practice_last_time_ms: Option<u64>,
}

#[derive(Serialize, Deserialize)]
struct CompactPreferences {
    version: u8,
    preferences: Preferences,
    saved_scrambles: Vec<CompactSavedScramble>,
    saved_algorithms: Vec<CompactSavedAlgorithm>,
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

impl TryFrom<&SavedScramble> for CompactSavedScramble {
    type Error = String;

    fn try_from(scramble: &SavedScramble) -> Result<Self, Self::Error> {
        Ok(Self {
            id: scramble.id.clone(),
            name: scramble.name.clone(),
            puzzle_key: scramble.puzzle_key.clone(),
            algorithm: compact_scramble::encode_scramble(&scramble.algorithm)?,
            created_at_ms: scramble.created_at_ms,
        })
    }
}

impl TryFrom<CompactSavedScramble> for SavedScramble {
    type Error = String;

    fn try_from(scramble: CompactSavedScramble) -> Result<Self, Self::Error> {
        Ok(Self {
            id: scramble.id,
            name: scramble.name,
            puzzle_key: scramble.puzzle_key,
            algorithm: compact_scramble::decode_scramble(&scramble.algorithm)?,
            created_at_ms: scramble.created_at_ms,
        })
    }
}

impl TryFrom<&SavedAlgorithm> for CompactSavedAlgorithm {
    type Error = String;

    fn try_from(algorithm: &SavedAlgorithm) -> Result<Self, Self::Error> {
        Ok(Self {
            id: algorithm.id.clone(),
            name: algorithm.name.clone(),
            category: algorithm.category.clone(),
            puzzle_key: algorithm.puzzle_key.clone(),
            algorithm: compact_scramble::encode_scramble(&algorithm.algorithm)?,
            notes: algorithm.notes.clone(),
            created_at_ms: algorithm.created_at_ms,
            last_practiced_at_ms: algorithm.last_practiced_at_ms,
            due_at_ms: algorithm.due_at_ms,
            repetitions: algorithm.repetitions,
            interval_days: algorithm.interval_days,
            review_count: algorithm.review_count,
            again_count: algorithm.again_count,
            hard_count: algorithm.hard_count,
            good_count: algorithm.good_count,
            easy_count: algorithm.easy_count,
            practice_attempts: algorithm.practice_attempts,
            practice_total_time_ms: algorithm.practice_total_time_ms,
            practice_best_time_ms: algorithm.practice_best_time_ms,
            practice_last_time_ms: algorithm.practice_last_time_ms,
        })
    }
}

impl TryFrom<CompactSavedAlgorithm> for SavedAlgorithm {
    type Error = String;

    fn try_from(algorithm: CompactSavedAlgorithm) -> Result<Self, Self::Error> {
        Ok(Self {
            id: algorithm.id,
            name: algorithm.name,
            category: algorithm.category,
            puzzle_key: algorithm.puzzle_key,
            algorithm: compact_scramble::decode_scramble(&algorithm.algorithm)?,
            notes: algorithm.notes,
            created_at_ms: algorithm.created_at_ms,
            last_practiced_at_ms: algorithm.last_practiced_at_ms,
            due_at_ms: algorithm.due_at_ms,
            repetitions: algorithm.repetitions,
            interval_days: algorithm.interval_days,
            review_count: algorithm.review_count,
            again_count: algorithm.again_count,
            hard_count: algorithm.hard_count,
            good_count: algorithm.good_count,
            easy_count: algorithm.easy_count,
            practice_attempts: algorithm.practice_attempts,
            practice_total_time_ms: algorithm.practice_total_time_ms,
            practice_best_time_ms: algorithm.practice_best_time_ms,
            practice_last_time_ms: algorithm.practice_last_time_ms,
        })
    }
}

impl TryFrom<&Preferences> for CompactPreferences {
    type Error = String;

    fn try_from(preferences: &Preferences) -> Result<Self, Self::Error> {
        let saved_scrambles = preferences.saved_scrambles.iter()
            .map(CompactSavedScramble::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        let saved_algorithms = preferences.saved_algorithms.iter()
            .map(CompactSavedAlgorithm::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        let mut preferences = preferences.clone();
        preferences.saved_scrambles.clear();
        preferences.saved_algorithms.clear();
        Ok(Self {
            version: STORAGE_FORMAT_VERSION,
            preferences,
            saved_scrambles,
            saved_algorithms,
        })
    }
}

impl TryFrom<CompactPreferences> for Preferences {
    type Error = String;

    fn try_from(compact: CompactPreferences) -> Result<Self, Self::Error> {
        if compact.version != STORAGE_FORMAT_VERSION {
            return Err(format!("未対応の設定保存形式です: {}", compact.version));
        }
        let mut preferences = compact.preferences;
        preferences.saved_scrambles = compact.saved_scrambles.into_iter()
            .map(SavedScramble::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        preferences.saved_algorithms = compact.saved_algorithms.into_iter()
            .map(SavedAlgorithm::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(preferences)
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

fn read_legacy_json<T: for<'de> Deserialize<'de>>(key: &str) -> Result<Option<T>, String> {
    let Some(raw) = browser_storage()?.get_item(key)
        .map_err(|error| format!("旧JSONデータを読み込めません: {error:?}"))?
    else {
        return Ok(None);
    };
    serde_json::from_str(&raw)
        .map(Some)
        .map_err(|error| format!("旧JSONデータを解析できません: {error}"))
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

    match read_legacy_json::<Vec<Solve>>(SOLVES_KEY) {
        Ok(Some(solves)) => {
            if let Err(error) = save_solves(&solves) {
                log_storage_error("旧JSON履歴のPostcard移行に失敗しました", &error);
            } else if let Ok(storage) = browser_storage() {
                let _ = storage.remove_item(SOLVES_KEY);
            }
            solves
        }
        Ok(None) => Vec::new(),
        Err(error) => {
            log_storage_error("旧JSON履歴を読み込めません", &error);
            Vec::new()
        }
    }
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
    match load_postcard::<CompactPreferences>(PREFERENCES_POSTCARD_KEY) {
        Ok(Some(preferences)) => match Preferences::try_from(preferences) {
            Ok(preferences) => return preferences,
            Err(error) => log_storage_error("Postcard設定を復元できません", &error),
        },
        Ok(None) => {}
        Err(error) => log_storage_error("Postcard設定を読み込めません", &error),
    }

    let mut preferences = match read_legacy_json::<Preferences>(PREFERENCES_KEY) {
        Ok(Some(preferences)) => preferences,
        Ok(None) => return Preferences::default(),
        Err(error) => {
            log_storage_error("旧JSON設定を読み込めません", &error);
            return Preferences::default();
        }
    };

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
    let compact = CompactPreferences::try_from(preferences)?;
    save_postcard(PREFERENCES_POSTCARD_KEY, &compact)
}
