use crate::scramble::PuzzleChoice;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen(inline_js = r#"
let soraScrambleWorker;
let soraScrambleRequestId = 0;
const soraScrambleRequests = new Map();

function getSoraScrambleWorker() {
    if (soraScrambleWorker) return soraScrambleWorker;

    // Use a classic bootstrap worker so dynamic-import and WASM initialization
    // failures can be returned as normal message responses.
    const worker = new Worker(
        new URL("scramble-worker-bootstrap.js", document.baseURI),
        { name: "sora-scramble-generator" }
    );
    worker.addEventListener("message", event => {
        const message = event.data || {};
        const pending = soraScrambleRequests.get(message.id);
        if (!pending) return;
        soraScrambleRequests.delete(message.id);
        if (message.ok) pending.resolve(message.json);
        else pending.reject(new Error(message.error || "スクランブル生成に失敗しました"));
    });
    worker.addEventListener("error", event => {
        const message = event.message || event.error?.message || "";
        const location = event.filename
            ? `${event.filename}:${event.lineno || 0}:${event.colno || 0}`
            : "";
        const details = [message, location].filter(Boolean).join(" (");
        const error = new Error(
            details
                ? `スクランブル生成Workerでエラーが発生しました: ${details}${location ? ")" : ""}`
                : "スクランブル生成Workerでエラーが発生しました（詳細情報を取得できませんでした）"
        );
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
        try {
            worker = getSoraScrambleWorker();
        } catch (error) {
            reject(error);
            return;
        }
        const id = ++soraScrambleRequestId;
        soraScrambleRequests.set(id, { resolve, reject });
        try {
            worker.postMessage({ id, puzzleKey, count, seed });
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

/// Generates a single scramble in a dedicated Web Worker.
pub async fn generate_one(choice: PuzzleChoice) -> Result<String, String> {
    let generated = generate_many(choice, 1, None).await?;
    generated
        .into_iter()
        .next()
        .ok_or_else(|| "Workerからスクランブルが返されませんでした".to_string())
}

/// Generates a batch without blocking the page's main thread.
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

    let promise = generate_scrambles_in_worker(choice.key, count as u32, seed.unwrap_or(""))
        .map_err(|error| format!("Workerを起動できません: {error:?}"))?;
    let value = JsFuture::from(promise)
        .await
        .map_err(|error| format!("スクランブル生成に失敗しました: {error:?}"))?;
    let json = value.as_string().ok_or_else(|| "Workerから不正な応答が返されました".to_string())?;
    let scrambles: Vec<String> = serde_json::from_str(&json)
        .map_err(|error| format!("Workerの結果を解析できません: {error}"))?;
    if scrambles.len() != count {
        return Err(format!("生成件数が一致しません（要求: {count} / 結果: {}）", scrambles.len()));
    }
    Ok(scrambles)
}
