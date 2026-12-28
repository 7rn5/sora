use crate::compact_scramble;
use crate::models::{Penalty, SavedAlgorithm, SavedScramble, Solve};
use crate::preferences::Preferences;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

const SOLVES_KEY: &str = "sora.solves.v1";
const PREFERENCES_KEY: &str = "sora.preferences.v1";
const SOLVES_POSTCARD_KEY: &str = "sora.solves.postcard.v1";
const LEGACY_PREFERENCES_POSTCARD_KEY: &str = "sora.preferences.postcard.v1";
const SOLVES_CHUNK_PREFIX: &str = "sora.solves.chunk.v2.";
const SOLVES_CHUNK_COUNT_KEY: &str = "sora.solves.chunks.v2";
const PREFERENCES_POSTCARD_KEY: &str = "sora.preferences.postcard.v2";
const STORAGE_FORMAT_VERSION: u8 = 1;
const PREFERENCES_STORAGE_VERSION: u8 = 2;
const MAX_SOLVES_PER_CHUNK: usize = 100;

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
struct CompactSolveChunk {
    version: u8,
    index: u32,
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
        let saved_scrambles = preferences
            .saved_scrambles
            .iter()
            .map(CompactSavedScramble::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        let saved_algorithms = preferences
            .saved_algorithms
            .iter()
            .map(CompactSavedAlgorithm::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        let mut preferences = preferences.clone();
        preferences.saved_scrambles.clear();
        preferences.saved_algorithms.clear();
        Ok(Self { version: PREFERENCES_STORAGE_VERSION, preferences, saved_scrambles, saved_algorithms })
    }
}

impl TryFrom<CompactPreferences> for Preferences {
    type Error = String;

    fn try_from(compact: CompactPreferences) -> Result<Self, Self::Error> {
        if compact.version != PREFERENCES_STORAGE_VERSION {
            return Err(format!("未対応の設定保存形式です: {}", compact.version));
        }
        let mut preferences = compact.preferences;
        preferences.saved_scrambles = compact
            .saved_scrambles
            .into_iter()
            .map(SavedScramble::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        preferences.saved_algorithms = compact
            .saved_algorithms
            .into_iter()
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

fn log_storage_error(message: &str, error: &str) {
    web_sys::console::error_1(&format!("sora: {message}: {error}").into());
}

fn decode_legacy_base64(value: &str) -> Result<Vec<u8>, String> {
    let binary = web_sys::window()
        .ok_or_else(|| "ブラウザーのウィンドウを取得できません。".to_string())?
        .atob(value)
        .map_err(|error| format!("旧PostcardデータのBase64が不正です: {error:?}"))?;
    Ok(binary.chars().map(|character| character as u8).collect())
}

fn read_legacy_json<T: for<'de> Deserialize<'de>>(key: &str) -> Result<Option<T>, String> {
    let Some(raw) = browser_storage()?
        .get_item(key)
        .map_err(|error| format!("旧JSONデータを読み込めません: {error:?}"))?
    else {
        return Ok(None);
    };
    serde_json::from_str(&raw)
        .map(Some)
        .map_err(|error| format!("旧JSONデータを解析できません: {error}"))
}

#[wasm_bindgen(inline_js = r#"
let soraDbPromise;
const soraIdbWriteQueues = new Map();

function soraOpenDb() {
    if (!soraDbPromise) {
        const opening = new Promise((resolve, reject) => {
            const request = indexedDB.open("sora-binary-storage", 1);
            let failed = false;

            const fail = error => {
                if (failed) return;
                failed = true;
                reject(error);
            };

            request.onupgradeneeded = () => {
                const db = request.result;
                if (!db.objectStoreNames.contains("records")) {
                    db.createObjectStore("records");
                }
            };
            request.onsuccess = () => {
                const db = request.result;
                if (failed) {
                    db.close();
                    return;
                }
                db.onversionchange = () => {
                    db.close();
                    soraDbPromise = undefined;
                };
                resolve(db);
            };
            request.onerror = () => fail(request.error || new Error("IndexedDBを開けません"));
            request.onblocked = () => fail(new Error("IndexedDBの更新がブロックされました"));
        });

        soraDbPromise = opening.catch(error => {
            soraDbPromise = undefined;
            throw error;
        });
    }
    return soraDbPromise;
}
export async function soraIdbGet(key) {
    const db = await soraOpenDb();
    return await new Promise((resolve, reject) => {
        const transaction = db.transaction("records", "readonly");
        const request = transaction.objectStore("records").get(key);
        request.onsuccess = () => resolve(request.result === undefined ? null : request.result);
        request.onerror = () => reject(request.error || new Error("IndexedDBの読み込みに失敗しました"));
        transaction.onabort = () => reject(transaction.error || new Error("IndexedDBの読み込みが中断されました"));
    });
}
export async function soraIdbSet(key, bytes) {
    const previousWrite = soraIdbWriteQueues.get(key) || Promise.resolve();
    const currentWrite = previousWrite.catch(() => undefined).then(async () => {
        const db = await soraOpenDb();
        await new Promise((resolve, reject) => {
            const transaction = db.transaction("records", "readwrite");
            transaction.objectStore("records").put(bytes, key);
            transaction.oncomplete = () => resolve();
            transaction.onerror = () => reject(transaction.error || new Error("IndexedDBの保存に失敗しました"));
            transaction.onabort = () => reject(transaction.error || new Error("IndexedDBの保存が中断されました"));
        });
    });

    soraIdbWriteQueues.set(key, currentWrite);
    try {
        await currentWrite;
    } finally {
        if (soraIdbWriteQueues.get(key) === currentWrite) {
            soraIdbWriteQueues.delete(key);
        }
    }
}
export async function soraIdbDelete(key) {
    const previousWrite = soraIdbWriteQueues.get(key) || Promise.resolve();
    await previousWrite.catch(() => undefined);
    const db = await soraOpenDb();
    await new Promise((resolve, reject) => {
        const transaction = db.transaction("records", "readwrite");
        transaction.objectStore("records").delete(key);
        transaction.oncomplete = () => resolve();
        transaction.onerror = () => reject(transaction.error || new Error("IndexedDBの削除に失敗しました"));
        transaction.onabort = () => reject(transaction.error || new Error("IndexedDBの削除が中断されました"));
    });
}
export async function soraIdbClear() {
    await Promise.all(
        Array.from(soraIdbWriteQueues.values(), write => write.catch(() => undefined))
    );
    const db = await soraOpenDb();
    await new Promise((resolve, reject) => {
        const transaction = db.transaction("records", "readwrite");
        transaction.objectStore("records").clear();
        transaction.oncomplete = () => resolve();
        transaction.onerror = () => reject(transaction.error || new Error("IndexedDBの全削除に失敗しました"));
        transaction.onabort = () => reject(transaction.error || new Error("IndexedDBの全削除が中断されました"));
    });
}
export async function soraIdbReplaceSolveChunks(chunks) {
    const queueKey = "sora.solves.chunk.v2";
    const previousWrite = soraIdbWriteQueues.get(queueKey) || Promise.resolve();
    const currentWrite = previousWrite.catch(() => undefined).then(async () => {
        const db = await soraOpenDb();
        await new Promise((resolve, reject) => {
            const transaction = db.transaction("records", "readwrite");
            const store = transaction.objectStore("records");
            const keysRequest = store.getAllKeys();
            keysRequest.onsuccess = () => {
                for (const key of keysRequest.result) {
                    if (typeof key === "string" && key.startsWith("sora.solves.chunk.v2.")) {
                        store.delete(key);
                    }
                }
                for (let index = 0; index < chunks.length; index += 1) {
                    store.put(chunks[index], "sora.solves.chunk.v2." + index);
                }
                store.put(chunks.length, "sora.solves.chunks.v2");
            };
            keysRequest.onerror = () => transaction.abort();
            transaction.oncomplete = () => resolve();
            transaction.onerror = () => reject(transaction.error || new Error("履歴チャンクの保存に失敗しました"));
            transaction.onabort = () => reject(transaction.error || new Error("履歴チャンクの保存が中断されました"));
        });
    });

    soraIdbWriteQueues.set(queueKey, currentWrite);
    try {
        await currentWrite;
    } finally {
        if (soraIdbWriteQueues.get(queueKey) === currentWrite) {
            soraIdbWriteQueues.delete(queueKey);
        }
    }
}
export async function soraIdbEstimate() {
    const db = await soraOpenDb();
    const dataUsage = await new Promise((resolve, reject) => {
        const transaction = db.transaction("records", "readonly");
        const store = transaction.objectStore("records");
        const keysRequest = store.getAllKeys();
        let totalBytes = 0;
        keysRequest.onsuccess = () => {
            const keys = keysRequest.result.filter(key =>
                typeof key === "string" &&
                (key.startsWith("sora.solves.chunk.v2.") ||
                 key === "sora.solves.chunks.v2" ||
                 key === "sora.preferences.postcard.v2" ||
                 key === "sora.solves.postcard.v1" ||
                 key === "sora.preferences.postcard.v1")
            );
            for (const key of keys) {
                const request = store.get(key);
                request.onsuccess = () => {
                    const value = request.result;
                    if (ArrayBuffer.isView(value)) totalBytes += value.byteLength;
                    else if (value instanceof ArrayBuffer) totalBytes += value.byteLength;
                    else if (typeof value === "number") totalBytes += 8;
                };
            }
        };
        transaction.oncomplete = () => resolve(totalBytes);
        transaction.onerror = () => reject(transaction.error || new Error("保存データ容量を読み取れません"));
        transaction.onabort = () => reject(transaction.error || new Error("保存データ容量の読み取りが中断されました"));
    });

    let quota = 0;
    if (navigator.storage && typeof navigator.storage.estimate === "function") {
        const estimate = await navigator.storage.estimate();
        quota = Number(estimate.quota) || 0;
    }
    return { usage: dataUsage, quota };
}
"#)]
extern "C" {
    #[wasm_bindgen(catch, js_name = soraIdbGet)]
    async fn idb_get(key: &str) -> Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>;

    #[wasm_bindgen(catch, js_name = soraIdbSet)]
    async fn idb_set(key: &str, bytes: &js_sys::Uint8Array) -> Result<(), wasm_bindgen::JsValue>;

    #[wasm_bindgen(catch, js_name = soraIdbDelete)]
    async fn idb_delete(key: &str) -> Result<(), wasm_bindgen::JsValue>;

    #[wasm_bindgen(catch, js_name = soraIdbClear)]
    async fn idb_clear() -> Result<(), wasm_bindgen::JsValue>;

    #[wasm_bindgen(catch, js_name = soraIdbReplaceSolveChunks)]
    async fn idb_replace_solve_chunks(chunks: &js_sys::Array) -> Result<(), wasm_bindgen::JsValue>;

    #[wasm_bindgen(catch, js_name = soraIdbEstimate)]
    async fn idb_estimate() -> Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>;
}

async fn read_idb_bytes(key: &str) -> Result<Option<Vec<u8>>, String> {
    let value =
        idb_get(key).await.map_err(|error| format!("IndexedDBを読み込めません: {error:?}"))?;
    if value.is_null() || value.is_undefined() {
        return Ok(None);
    }
    Ok(Some(js_sys::Uint8Array::new(&value).to_vec()))
}

async fn write_idb_bytes(key: &str, bytes: Vec<u8>) -> Result<(), String> {
    let array = js_sys::Uint8Array::from(bytes.as_slice());
    idb_set(key, &array).await.map_err(|error| format!("IndexedDBへ保存できません: {error:?}"))?;
    Ok(())
}

async fn load_postcard<T: for<'de> Deserialize<'de>>(key: &str) -> Result<Option<T>, String> {
    let Some(bytes) = read_idb_bytes(key).await? else {
        return Ok(None);
    };
    postcard::from_bytes(&bytes)
        .map(Some)
        .map_err(|error| format!("IndexedDBのPostcardデータを読み込めません: {error}"))
}

async fn save_postcard<T: Serialize>(key: &str, value: &T) -> Result<(), String> {
    let bytes = postcard::to_allocvec(value)
        .map_err(|error| format!("Postcardデータを生成できません: {error}"))?;
    write_idb_bytes(key, bytes).await
}

async fn load_chunked_solves_async() -> Result<Option<Vec<Solve>>, String> {
    let count_value = idb_get(SOLVES_CHUNK_COUNT_KEY)
        .await
        .map_err(|error| format!("履歴チャンク数を読み込めません: {error:?}"))?;
    if count_value.is_null() || count_value.is_undefined() {
        return Ok(None);
    }
    let count = count_value
        .as_f64()
        .filter(|value| value.is_finite() && *value >= 0.0 && value.fract() == 0.0)
        .ok_or_else(|| "履歴チャンク数が正しくありません".to_string())? as usize;
    if count > 10_000_000 {
        return Err("履歴チャンク数が上限を超えています".to_string());
    }

    let mut solves = Vec::new();
    for index in 0..count {
        let key = format!("{SOLVES_CHUNK_PREFIX}{index}");
        let bytes = read_idb_bytes(&key)
            .await?
            .ok_or_else(|| format!("履歴チャンク{}が見つかりません", index + 1))?;
        let chunk: CompactSolveChunk = postcard::from_bytes(&bytes)
            .map_err(|error| format!("履歴チャンク{}を解析できません: {error}", index + 1))?;
        if chunk.version != STORAGE_FORMAT_VERSION
            || chunk.index != index as u32
            || chunk.solves.len() > MAX_SOLVES_PER_CHUNK
            || (index + 1 < count && chunk.solves.len() != MAX_SOLVES_PER_CHUNK)
        {
            return Err(format!("履歴チャンク{}の形式が正しくありません", index + 1));
        }
        let decoded = chunk.solves.into_iter().map(Solve::try_from).collect::<Result<Vec<_>, _>>()?;
        solves.extend(decoded);
    }
    Ok(Some(solves))
}

async fn save_solves_chunked_async(solves: &[Solve]) -> Result<(), String> {
    let chunks = solves
        .chunks(MAX_SOLVES_PER_CHUNK)
        .enumerate()
        .map(|(index, solves)| {
            let compact = solves.iter().map(CompactSolve::try_from).collect::<Result<Vec<_>, _>>()?;
            postcard::to_allocvec(&CompactSolveChunk {
                version: STORAGE_FORMAT_VERSION,
                index: index as u32,
                solves: compact,
            })
            .map_err(|error| format!("履歴チャンクを生成できません: {error}"))
        })
        .collect::<Result<Vec<_>, _>>()?;

    let encoded_chunks = js_sys::Array::new();
    for chunk in chunks {
        encoded_chunks.push(&js_sys::Uint8Array::from(chunk.as_slice()));
    }
    idb_replace_solve_chunks(&encoded_chunks)
        .await
        .map_err(|error| format!("履歴チャンクをIndexedDBへ保存できません: {error:?}"))?;
    idb_delete(SOLVES_POSTCARD_KEY)
        .await
        .map_err(|error| format!("旧履歴データを整理できません: {error:?}"))?;
    Ok(())
}

async fn migrate_old_postcard<T: for<'de> Deserialize<'de> + Serialize>(
    old_key: &str,
    new_key: &str,
) -> Result<Option<T>, String> {
    let storage = browser_storage()?;
    let Some(encoded) = storage
        .get_item(old_key)
        .map_err(|error| format!("旧Postcardデータを読み込めません: {error:?}"))?
    else {
        return Ok(None);
    };
    let bytes = decode_legacy_base64(&encoded)?;
    let value: T = postcard::from_bytes(&bytes)
        .map_err(|error| format!("旧Postcardデータを解析できません: {error}"))?;
    save_postcard(new_key, &value).await?;
    Ok(Some(value))
}

fn remove_legacy_keys(postcard_key: &str, json_key: &str) {
    if let Ok(storage) = browser_storage() {
        let _ = storage.remove_item(postcard_key);
        let _ = storage.remove_item(json_key);
    }
}

fn decode_solves(history: CompactSolveHistory) -> Result<Vec<Solve>, String> {
    if history.version != STORAGE_FORMAT_VERSION {
        return Err(format!("未対応のsolve保存形式です: {}", history.version));
    }
    history.solves.into_iter().map(Solve::try_from).collect()
}

async fn load_solves_async() -> Vec<Solve> {
    match load_chunked_solves_async().await {
        Ok(Some(solves)) => {
            remove_legacy_keys(SOLVES_POSTCARD_KEY, SOLVES_KEY);
            return solves;
        }
        Ok(None) => {}
        Err(error) => log_storage_error("分割されたIndexedDB履歴を読み込めません", &error),
    }

    // Keep the original monolithic record until every replacement chunk is committed.
    match load_postcard::<CompactSolveHistory>(SOLVES_POSTCARD_KEY).await {
        Ok(Some(history)) => match decode_solves(history) {
            Ok(solves) => {
                if let Err(error) = save_solves_chunked_async(&solves).await {
                    log_storage_error("旧履歴の分割移行に失敗しました", &error);
                }
                remove_legacy_keys(SOLVES_POSTCARD_KEY, SOLVES_KEY);
                return solves;
            }
            Err(error) => log_storage_error("IndexedDB履歴を復元できません", &error),
        },
        Ok(None) => {}
        Err(error) => log_storage_error("IndexedDB履歴を読み込めません", &error),
    }

    match migrate_old_postcard::<CompactSolveHistory>(
        "sora.solves.postcard.v1",
        SOLVES_POSTCARD_KEY,
    )
    .await
    {
        Ok(Some(history)) => match decode_solves(history) {
            Ok(solves) => {
                if let Err(error) = save_solves_chunked_async(&solves).await {
                    log_storage_error("旧Postcard履歴の分割移行に失敗しました", &error);
                }
                remove_legacy_keys("sora.solves.postcard.v1", SOLVES_KEY);
                return solves;
            }
            Err(error) => log_storage_error("旧Postcard履歴を復元できません", &error),
        },
        Ok(None) => {}
        Err(error) => log_storage_error("旧Postcard履歴の移行に失敗しました", &error),
    }

    match read_legacy_json::<Vec<Solve>>(SOLVES_KEY) {
        Ok(Some(solves)) => {
            if let Err(error) = save_solves_chunked_async(&solves).await {
                log_storage_error("旧JSON履歴の分割移行に失敗しました", &error);
            } else {
                remove_legacy_keys("sora.solves.postcard.v1", SOLVES_KEY);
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

fn decode_legacy_preferences(bytes: &[u8]) -> Result<Preferences, String> {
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

async fn load_preferences_async() -> Preferences {
    match load_postcard::<CompactPreferences>(PREFERENCES_POSTCARD_KEY).await {
        Ok(Some(compact)) => match Preferences::try_from(compact).and_then(|preferences| {
            preferences.validate_for_storage()?;
            Ok(preferences)
        }) {
            Ok(preferences) => {
                if let Err(error) = idb_delete(LEGACY_PREFERENCES_POSTCARD_KEY).await {
                    log_storage_error("旧IndexedDB設定を整理できません", &format!("{error:?}"));
                }
                remove_legacy_keys(LEGACY_PREFERENCES_POSTCARD_KEY, PREFERENCES_KEY);
                return preferences;
            },
            Err(error) => log_storage_error("IndexedDB設定を復元できません", &error),
        },
        Ok(None) => {}
        Err(error) => log_storage_error("IndexedDB設定を読み込めません", &error),
    }

    match read_idb_bytes(LEGACY_PREFERENCES_POSTCARD_KEY).await {
        Ok(Some(bytes)) => match decode_legacy_preferences(&bytes) {
            Ok(preferences) => {
                match save_preferences_async(&preferences).await {
                    Ok(()) => {
                        if let Err(error) = idb_delete(LEGACY_PREFERENCES_POSTCARD_KEY).await {
                            log_storage_error("旧IndexedDB設定を整理できません", &format!("{error:?}"));
                        }
                        remove_legacy_keys(LEGACY_PREFERENCES_POSTCARD_KEY, PREFERENCES_KEY);
                    }
                    Err(error) => log_storage_error("旧設定の移行に失敗しました", &error),
                }
                return preferences;
            }
            Err(error) => log_storage_error("旧IndexedDB設定を復元できません", &error),
        },
        Ok(None) => {}
        Err(error) => log_storage_error("旧IndexedDB設定を読み込めません", &error),
    }

    let legacy_local = browser_storage().and_then(|storage| {
        storage
            .get_item(LEGACY_PREFERENCES_POSTCARD_KEY)
            .map_err(|error| format!("旧Postcard設定を読み込めません: {error:?}"))
    });
    if let Ok(Some(encoded)) = legacy_local {
        match decode_legacy_base64(&encoded).and_then(|bytes| decode_legacy_preferences(&bytes)) {
            Ok(preferences) => {
                if let Err(error) = save_preferences_async(&preferences).await {
                    log_storage_error("旧LocalStorage設定の移行に失敗しました", &error);
                } else {
                    remove_legacy_keys(LEGACY_PREFERENCES_POSTCARD_KEY, PREFERENCES_KEY);
                }
                return preferences;
            }
            Err(error) => log_storage_error("旧LocalStorage設定を復元できません", &error),
        }
    }

    let mut preferences = match read_legacy_json::<Preferences>(PREFERENCES_KEY) {
        Ok(Some(preferences)) => preferences,
        Ok(None) => return Preferences::default(),
        Err(error) => {
            log_storage_error("旧JSON設定を読み込めません", &error);
            return Preferences::default();
        }
    };
    if let Err(error) = preferences.validate_for_storage() {
        log_storage_error("旧JSON設定を復元できません", &error);
        return Preferences::default();
    }

    if preferences.migrate_legacy_light_palette() {
        web_sys::console::info_1(&"sora: legacy palette migrated".into());
    }

    if let Err(error) = save_preferences_async(&preferences).await {
        log_storage_error("旧JSON設定のIndexedDB移行に失敗しました", &error);
    } else {
        remove_legacy_keys(LEGACY_PREFERENCES_POSTCARD_KEY, PREFERENCES_KEY);
    }
    preferences
}

async fn save_preferences_async(preferences: &Preferences) -> Result<(), String> {
    let compact = CompactPreferences::try_from(preferences)?;
    save_postcard(PREFERENCES_POSTCARD_KEY, &compact).await?;
    idb_delete(LEGACY_PREFERENCES_POSTCARD_KEY)
        .await
        .map_err(|error| format!("旧設定データを整理できません: {error:?}"))?;
    remove_legacy_keys(LEGACY_PREFERENCES_POSTCARD_KEY, PREFERENCES_KEY);
    Ok(())
}

pub async fn load_initial_data() -> (Vec<Solve>, Preferences) {
    futures_util::future::join(load_solves_async(), load_preferences_async()).await
}

pub async fn save_solves(solves: Vec<Solve>) -> Result<(), String> {
    save_solves_chunked_async(&solves).await
}

pub async fn save_preferences(preferences: &Preferences) -> Result<(), String> {
    save_preferences_async(preferences).await
}

/// Removes only the solve history. Preferences and saved algorithms remain untouched.
pub async fn clear_solves() -> Result<(), String> {
    idb_replace_solve_chunks(&js_sys::Array::new())
        .await
        .map_err(|error| format!("分割履歴データを削除できません: {error:?}"))?;
    idb_delete(SOLVES_POSTCARD_KEY)
        .await
        .map_err(|error| format!("旧履歴データを削除できません: {error:?}"))?;
    if let Ok(storage) = browser_storage() {
        let _ = storage.remove_item(SOLVES_KEY);
        let _ = storage.remove_item(SOLVES_POSTCARD_KEY);
    }
    Ok(())
}

/// Clears all sora records in IndexedDB and removes legacy LocalStorage records.
pub async fn clear_all_data() -> Result<(), String> {
    idb_clear().await.map_err(|error| format!("保存データをすべて削除できません: {error:?}"))?;
    if let Ok(storage) = browser_storage() {
        for key in [
            SOLVES_KEY,
            PREFERENCES_KEY,
            SOLVES_POSTCARD_KEY,
            LEGACY_PREFERENCES_POSTCARD_KEY,
            PREFERENCES_POSTCARD_KEY,
        ] {
            storage
                .remove_item(key)
                .map_err(|error| format!("旧保存データを削除できません: {error:?}"))?;
        }
    }
    Ok(())
}

/// Returns sora's stored payload size and the browser's origin quota in bytes.
pub async fn estimate_storage() -> Result<Option<(u64, u64)>, String> {
    let estimate =
        idb_estimate().await.map_err(|error| format!("保存容量を取得できません: {error:?}"))?;
    if estimate.is_null() || estimate.is_undefined() {
        return Ok(None);
    }
    let usage = js_sys::Reflect::get(&estimate, &wasm_bindgen::JsValue::from_str("usage"))
        .map_err(|error| format!("保存容量を読み取れません: {error:?}"))?
        .as_f64()
        .unwrap_or(0.0)
        .max(0.0) as u64;
    let quota = js_sys::Reflect::get(&estimate, &wasm_bindgen::JsValue::from_str("quota"))
        .map_err(|error| format!("保存上限を読み取れません: {error:?}"))?
        .as_f64()
        .unwrap_or(0.0)
        .max(0.0) as u64;
    Ok(Some((usage, quota)))
}
