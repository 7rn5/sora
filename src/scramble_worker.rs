use crate::scramble::PuzzleChoice;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen(inline_js = r#"
let soraScrambleWorker;
let soraScrambleRequestId = 0;
const soraScrambleRequests = new Map();

// This inline JavaScript is emitted into Trunk's hash-addressed ES module.
// import.meta.url therefore always identifies the exact WASM glue module.
function getSoraWasmModuleUrl() {
    return import.meta.url;
}

function getSoraScrambleWorker() {
    if (soraScrambleWorker) return soraScrambleWorker;

    const workerUrl = new URL("/scramble-worker-bootstrap.js", window.location.origin);
    const worker = new Worker(workerUrl, { name: "sora-scramble-generator" });
    worker.addEventListener("message", event => {
        const message = event.data || {};
        const pending = soraScrambleRequests.get(message.id);
        if (!pending) return;
        soraScrambleRequests.delete(message.id);
        if (message.ok) pending.resolve(message.json);
        else pending.reject(new Error(message.error || "スクランブル生成に失敗しました"));
    });
    worker.addEventListener("error", event => {
        event.preventDefault();
        const message = event.message || event.error?.message || "Workerスクリプトを読み込めませんでした";
        const location = event.filename
            ? `${event.filename}:${event.lineno || 0}:${event.colno || 0}`
            : workerUrl.href;
        const error = new Error(`スクランブル生成Workerの起動に失敗しました: ${message} (${location})`);
        for (const pending of soraScrambleRequests.values()) pending.reject(error);
        soraScrambleRequests.clear();
        worker.terminate();
        if (soraScrambleWorker === worker) soraScrambleWorker = undefined;
    });
    worker.addEventListener("messageerror", () => {
        const error = new Error("Workerからの応答を読み取れませんでした");
        for (const pending of soraScrambleRequests.values()) pending.reject(error);
        soraScrambleRequests.clear();
        worker.terminate();
        if (soraScrambleWorker === worker) soraScrambleWorker = undefined;
    });
    soraScrambleWorker = worker;
    return worker;
}

export function soraGenerateScramblesInWorker(puzzleKey, count, seed) {
    return new Promise((resolve, reject) => {
        let worker;
        let wasmModuleUrl;
        try {
            wasmModuleUrl = getSoraWasmModuleUrl();
            worker = getSoraScrambleWorker();
        } catch (error) {
            reject(error);
            return;
        }
        const id = ++soraScrambleRequestId;
        soraScrambleRequests.set(id, { resolve, reject });
        try {
            worker.postMessage({ id, puzzleKey, count, seed, wasmModuleUrl });
        } catch (error) {
            soraScrambleRequests.delete(id);
            reject(error);
        }
    });
}
"#)]
extern "C" {
    #[wasm_bindgen(catch, js_name = soraGenerateScramblesInWorker)]
    fn generate_scrambles_in_worker(
        puzzle_key: &str,
        count: u32,
        seed: &str,
    ) -> Result<js_sys::Promise, JsValue>;
}

/// Generates a single scramble, preferring a dedicated Web Worker.
pub async fn generate_one(choice: PuzzleChoice) -> Result<String, String> {
    let generated = generate_many(choice, 1, None).await?;
    generated
        .into_iter()
        .next()
        .ok_or_else(|| "スクランブル生成結果が空でした".to_string())
}

/// Generates a batch in a Worker, falling back to the local WASM runtime if
/// the browser cannot start or communicate with the Worker.
pub async fn generate_many(
    choice: PuzzleChoice,
    count: usize,
    seed: Option<&str>,
) -> Result<Vec<String>, String> {
    if count == 0 || count > crate::scramble::MAX_SCRAMBLE_BATCH_SIZE {
        return Err(format!(
            "生成数は1〜{}件の範囲で指定してください。",
            crate::scramble::MAX_SCRAMBLE_BATCH_SIZE
        ));
    }
    if seed.is_some_and(|value| value.trim().is_empty() || value.chars().count() > 128) {
        return Err("シードは1〜128文字で指定してください。".to_string());
    }

    let worker_result = async {
        let promise = generate_scrambles_in_worker(choice.key, count as u32, seed.unwrap_or(""))
            .map_err(|error| format!("Workerを起動できません: {error:?}"))?;
        let value = JsFuture::from(promise)
            .await
            .map_err(|error| format!("Worker実行エラー: {error:?}"))?;
        let json = value
            .as_string()
            .ok_or_else(|| "Workerから不正な応答が返されました".to_string())?;
        let scrambles: Vec<String> = serde_json::from_str(&json)
            .map_err(|error| format!("Workerの結果を解析できません: {error}"))?;
        if scrambles.len() != count {
            return Err(format!(
                "生成件数が一致しません（要求: {count} / 結果: {}）",
                scrambles.len()
            ));
        }
        Ok(scrambles)
    }
    .await;

    match worker_result {
        Ok(scrambles) => Ok(scrambles),
        Err(worker_error) => {
            web_sys::console::warn_1(&JsValue::from_str(&format!(
                "Worker生成に失敗したため、メインスレッドで再試行します: {worker_error}"
            )));

            let local_result = match seed {
                Some(seed) => crate::scramble::generate_seeded_many(choice, seed, count),
                None => crate::scramble::generate_many(choice, count),
            };

            local_result.map_err(|local_error| {
                format!(
                    "Worker生成エラー: {worker_error}。ローカル生成エラー: {local_error}"
                )
            })
        }
    }
}


/// Site-internal WASM entry point. The website Worker calls this directly;
/// the public `window.sora` API remains implemented separately in api.rs.
#[wasm_bindgen]
pub fn sora_site_generate_scrambles(puzzle_key: &str, count: u32) -> Result<String, JsValue> {
    let choice = crate::scramble::PUZZLES
        .iter()
        .copied()
        .find(|puzzle| puzzle.key == puzzle_key)
        .ok_or_else(|| JsValue::from_str("未対応のパズル形式です。"))?;
    let scrambles = crate::scramble::generate_many(choice, count as usize)
        .map_err(|error| JsValue::from_str(&error))?;
    serde_json::to_string(&scrambles)
        .map_err(|error| JsValue::from_str(&format!("JSON変換に失敗しました: {error}")))
}

/// Seeded site-internal entry point, separate from the public API wrappers.
#[wasm_bindgen]
pub fn sora_site_generate_seeded_scrambles(
    puzzle_key: &str,
    seed: &str,
    count: u32,
) -> Result<String, JsValue> {
    let choice = crate::scramble::PUZZLES
        .iter()
        .copied()
        .find(|puzzle| puzzle.key == puzzle_key)
        .ok_or_else(|| JsValue::from_str("未対応のパズル形式です。"))?;
    let scrambles = crate::scramble::generate_seeded_many(choice, seed, count as usize)
        .map_err(|error| JsValue::from_str(&error))?;
    serde_json::to_string(&scrambles)
        .map_err(|error| JsValue::from_str(&format!("JSON変換に失敗しました: {error}")))
}
