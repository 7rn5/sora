use crate::scramble::PuzzleChoice;
use js_sys::{Object, Reflect};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{DedicatedWorkerGlobalScope, MessageEvent};

thread_local! {
    static WORKER_MESSAGE_HANDLER: RefCell<Option<Closure<dyn FnMut(MessageEvent)>>> =
        const { RefCell::new(None) };
}

#[wasm_bindgen(inline_js = r#"
let soraScrambleWorker;
let soraScrambleRequestId = 0;
const soraScrambleRequests = new Map();

function getSoraWasmModuleUrl() {
    // Trunk injects a modulepreload link for the hashed wasm-bindgen loader.
    // The import.meta.url inside this inline_js snippet points to inline0.js,
    // not to the main sora-<hash>.js loader.
    const moduleLink = Array.from(
        document.querySelectorAll('link[rel="modulepreload"][href]')
    ).find(link => {
        const pathname = new URL(link.href, document.baseURI).pathname;
        return /\\/sora(?:-[^/]+)?\\.js$/i.test(pathname);
    });

    if (!moduleLink) {
        throw new Error("Trunkが生成したsora WASMモジュールのURLを確認できません");
    }

    const moduleUrl = moduleLink.href;
    console.info("[sora Worker] WASMモジュールURL:", moduleUrl);
    return moduleUrl;
}
function getSoraScrambleWorker() {
    if (soraScrambleWorker) return soraScrambleWorker;

    const workerUrl = "/scramble-worker-bootstrap.js";
    console.info("[sora Worker] 起動URL:", new URL(workerUrl, window.location.href).href);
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
            : new URL(workerUrl, window.location.href).href;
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

fn worker_scope() -> Result<DedicatedWorkerGlobalScope, JsValue> {
    Ok(js_sys::global().dyn_into::<DedicatedWorkerGlobalScope>()?)
}

fn set_response_field(
    response: &Object,
    key: &str,
    value: &JsValue,
) -> Result<(), JsValue> {
    Reflect::set(response, &JsValue::from_str(key), value).map(|_| ())
}

/// Handles one Worker message and performs all scramble work in Rust.
#[wasm_bindgen]
pub fn sora_handle_scramble_message(data: JsValue) {
    let id = Reflect::get(&data, &JsValue::from_str("id")).unwrap_or(JsValue::NULL);
    let puzzle_key = Reflect::get(&data, &JsValue::from_str("puzzleKey"))
        .ok()
        .and_then(|value| value.as_string())
        .unwrap_or_default();
    let count = Reflect::get(&data, &JsValue::from_str("count"))
        .ok()
        .and_then(|value| value.as_f64())
        .unwrap_or_default() as usize;
    let seed = Reflect::get(&data, &JsValue::from_str("seed"))
        .ok()
        .and_then(|value| value.as_string())
        .unwrap_or_default();

    let result = crate::scramble::PUZZLES
        .iter()
        .copied()
        .find(|puzzle| puzzle.key == puzzle_key)
        .ok_or_else(|| "未対応のパズル形式です。".to_string())
        .and_then(|choice| {
            if seed.is_empty() {
                crate::scramble::generate_many(choice, count)
            } else {
                crate::scramble::generate_seeded_many(choice, &seed, count)
            }
        });

    let response = Object::new();
    let _ = set_response_field(&response, "id", &id);
    match result.and_then(|scrambles| {
        serde_json::to_string(&scrambles)
            .map_err(|error| format!("JSON変換に失敗しました: {error}"))
    }) {
        Ok(json) => {
            let _ = set_response_field(&response, "ok", &JsValue::TRUE);
            let _ = set_response_field(&response, "json", &JsValue::from_str(&json));
        }
        Err(error) => {
            let _ = set_response_field(&response, "ok", &JsValue::FALSE);
            let _ = set_response_field(&response, "error", &JsValue::from_str(&error));
        }
    }

    if let Ok(scope) = worker_scope() {
        if let Err(error) = scope.post_message(response.as_ref()) {
            web_sys::console::error_2(
                &JsValue::from_str("[sora Worker] 応答の送信に失敗しました:"),
                &error,
            );
        }
    }
}

/// Installs the message listener after the Worker WASM module is initialized.
#[wasm_bindgen]
pub fn sora_initialize_scramble_worker() -> Result<(), JsValue> {
    let scope = worker_scope()?;
    let handler = Closure::wrap(Box::new(move |event: MessageEvent| {
        sora_handle_scramble_message(event.data());
    }) as Box<dyn FnMut(MessageEvent)>);

    scope.add_event_listener_with_callback("message", handler.as_ref().unchecked_ref())?;
    WORKER_MESSAGE_HANDLER.with(|stored| {
        *stored.borrow_mut() = Some(handler);
    });
    Ok(())
}
