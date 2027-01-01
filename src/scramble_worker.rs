use crate::scramble::PuzzleChoice;
use js_sys::{Object, Reflect};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::DedicatedWorkerGlobalScope;

const PREFETCH_QUEUE_CAPACITY: usize = 3;

thread_local! {
    static SCRAMBLE_QUEUES: RefCell<HashMap<&'static str, VecDeque<String>>> =
        RefCell::new(HashMap::new());
    static SCRAMBLE_PREFETCH_IN_PROGRESS: RefCell<HashSet<&'static str>> =
        RefCell::new(HashSet::new());
}

#[wasm_bindgen(inline_js = r#"
export function soraScramblePerformanceNow() {
    return globalThis.performance?.now?.() ?? Date.now();
}
"#)]
extern "C" {
    #[wasm_bindgen(js_name = soraScramblePerformanceNow)]
    fn high_resolution_now() -> f64;
}

#[wasm_bindgen(inline_js = r#"
let soraScrambleWorker;
let soraScrambleRequestId = 0;
const soraScrambleRequests = new Map();
const SORA_SCRAMBLE_REQUEST_TIMEOUT_MS = 180_000;

function resetSoraScrambleWorker(worker, error) {
    for (const pending of soraScrambleRequests.values()) {
        clearTimeout(pending.timeoutId);
        pending.reject(error);
    }
    soraScrambleRequests.clear();
    worker.terminate();
    if (soraScrambleWorker === worker) soraScrambleWorker = undefined;
}

function getSoraWasmModuleUrl() {
    // Trunk injects a modulepreload link for the hashed wasm-bindgen loader.
    // The import.meta.url inside this inline_js snippet points to inline0.js,
    // not to the main sora-<hash>.js loader.
    const moduleLink = Array.from(
        document.querySelectorAll('link[rel="modulepreload"][href]')
    ).find(link => {
        const pathname = new URL(link.href, document.baseURI).pathname;
        return /\/sora(?:-[^/]+)?\.js$/i.test(pathname);
    });

    if (!moduleLink) {
        throw new Error("Trunkが生成したsora WASMモジュールのURLを確認できません");
    }

    const moduleUrl = moduleLink.href;
    console.info("[sora Worker] WASMモジュールURL:", moduleUrl);
    return moduleUrl;
}
function getSoraWasmUrl() {
    // Trunk emits the content-hashed WASM file as a fetch preload.
    const wasmLink = Array.from(
        document.querySelectorAll('link[rel="preload"][as="fetch"][href]')
    ).find(link => {
        const pathname = new URL(link.href, document.baseURI).pathname;
        return /\/sora-[^/]+_bg\.wasm$/i.test(pathname);
    });

    if (!wasmLink) {
        throw new Error("Trunkが生成したハッシュ付きWASMファイルのURLを確認できません");
    }

    const wasmUrl = wasmLink.href;
    console.info("[sora Worker] WASMバイナリURL:", wasmUrl);
    return wasmUrl;
}
function getSoraScrambleWorker() {
    if (soraScrambleWorker) return soraScrambleWorker;

    const workerUrl = "./scramble-worker-bootstrap.js";
    console.info("[sora Worker] 起動URL:", new URL(workerUrl, window.location.href).href);
    const worker = new Worker(workerUrl, { name: "sora-scramble-generator" });
    worker.addEventListener("message", event => {
        const message = event.data || {};
        const pending = soraScrambleRequests.get(message.id);
        if (!pending) {
            console.warn("[sora Worker][WARN] 未登録のリクエストIDを持つ応答を受信しました:", message.id);
            return;
        }
        soraScrambleRequests.delete(message.id);
        clearTimeout(pending.timeoutId);
        const elapsedMs = Number((performance.now() - pending.startedAt).toFixed(3));
        if (message.ok) {
            console.info("[sora Worker][INFO] 応答を受信しました:", {
                requestId: message.id,
                elapsedMs,
                resultCount: pending.count
            });
            pending.resolve(message.json);
        } else {
            console.error("[sora Worker][ERROR] 生成エラー応答を受信しました:", {
                requestId: message.id,
                elapsedMs,
                error: message.error || "スクランブル生成に失敗しました"
            });
            pending.reject(new Error(message.error || "スクランブル生成に失敗しました"));
        }
    });
    console.info("[sora Worker][INFO] Workerインスタンスを作成しました");
    worker.addEventListener("error", event => {
        event.preventDefault();
        const message = event.message || event.error?.message || "Workerスクリプトを読み込めませんでした";
        const location = event.filename
            ? `${event.filename}:${event.lineno || 0}:${event.colno || 0}`
            : new URL(workerUrl, window.location.href).href;
        console.error("[sora Worker][ERROR] Worker実行環境でエラーが発生しました:", {
            message,
            location,
            pendingRequests: soraScrambleRequests.size
        });
        const error = new Error(`スクランブル生成Workerの起動に失敗しました: ${message} (${location})`);
        resetSoraScrambleWorker(worker, error);
    });
    worker.addEventListener("messageerror", event => {
        console.error("[sora Worker][ERROR] Worker応答のデシリアライズに失敗しました:", event);
        const error = new Error("Workerからの応答を読み取れませんでした");
        resetSoraScrambleWorker(worker, error);
    });
    soraScrambleWorker = worker;
    return worker;
}

function postSoraWorkerRequest(payload, count) {
    return new Promise((resolve, reject) => {
        let worker;
        let wasmModuleUrl;
        let wasmUrl;
        try {
            wasmModuleUrl = getSoraWasmModuleUrl();
            wasmUrl = getSoraWasmUrl();
            worker = getSoraScrambleWorker();
        } catch (error) {
            reject(error);
            return;
        }
        const id = ++soraScrambleRequestId;
        const timeoutId = setTimeout(() => {
            if (!soraScrambleRequests.has(id)) return;
            const error = new Error(
                "SORA_SCRAMBLE_WORKER_TIMEOUT: Worker request " + id + " timed out"
            );
            console.error("[sora Worker][ERROR] リクエストがタイムアウトしました:", {
                requestId: id,
                timeoutMs: SORA_SCRAMBLE_REQUEST_TIMEOUT_MS,
                pendingRequests: soraScrambleRequests.size
            });
            // A timed-out Worker may still be running synchronously. Terminate it and
            // reject every request assigned to it so the next request can create a fresh one.
            resetSoraScrambleWorker(worker, error);
        }, SORA_SCRAMBLE_REQUEST_TIMEOUT_MS);
        soraScrambleRequests.set(id, {
            resolve,
            reject,
            count,
            startedAt: performance.now(),
            timeoutId
        });
        console.debug("[sora Worker][DEBUG] リクエストを送信します:", {
            requestId: id,
            ...payload
        });
        try {
            worker.postMessage({ id, ...payload, wasmModuleUrl, wasmUrl });
            console.debug("[sora Worker][DEBUG] postMessageが完了しました:", { requestId: id });
        } catch (error) {
            clearTimeout(timeoutId);
            soraScrambleRequests.delete(id);
            console.error("[sora Worker][ERROR] リクエスト送信に失敗しました:", {
                requestId: id,
                error
            });
            reject(error);
        }
    });
}

export function soraGenerateScramblesInWorker(puzzleKey, count, seed) {
    return postSoraWorkerRequest({ puzzleKey, count, seed }, count);
}

export function soraInitializeScrambleWorkerInWorker(puzzleKey) {
    return postSoraWorkerRequest({ kind: "initialize", puzzleKey, count: 0, seed: "" }, 0);
}
"#)]
extern "C" {
    #[wasm_bindgen(catch, js_name = soraGenerateScramblesInWorker)]
    fn generate_scrambles_in_worker(
        puzzle_key: &str,
        count: u32,
        seed: &str,
    ) -> Result<js_sys::Promise, JsValue>;

    #[wasm_bindgen(catch, js_name = soraInitializeScrambleWorkerInWorker)]
    fn initialize_scramble_worker_in_worker(
        puzzle_key: &str,
    ) -> Result<js_sys::Promise, JsValue>;
}

/// Starts the dedicated Worker and initializes its WASM/search tables in the background.
pub fn start_worker_prewarm(choice: PuzzleChoice) {
    wasm_bindgen_futures::spawn_local(async move {
        let result = async {
            let promise = initialize_scramble_worker_in_worker(choice.key)
                .map_err(|error| format!("Workerを起動できません: {error:?}"))?;
            JsFuture::from(promise)
                .await
                .map_err(|error| format!("Worker初期化エラー: {error:?}"))?;
            Ok::<(), String>(())
        }.await;

        match result {
            Ok(()) => web_sys::console::info_1(&JsValue::from_str(&format!(
                "[sora Scramble][INFO] 起動時Worker先行初期化が完了しました: puzzle={}",
                choice.key
            ))),
            Err(error) => web_sys::console::warn_1(&JsValue::from_str(&format!(
                "[sora Scramble][WARN] 起動時Worker先行初期化に失敗しました: puzzle={}, error={}",
                choice.key, error
            ))),
        }
    });
}

/// Starts filling the per-puzzle queue without blocking the timer UI.
pub fn start_prefetch(choice: PuzzleChoice) {
    let queued = SCRAMBLE_QUEUES.with(|queues| {
        queues.borrow().get(choice.key).map_or(0, VecDeque::len)
    });
    if queued >= PREFETCH_QUEUE_CAPACITY {
        return;
    }

    let should_start = SCRAMBLE_PREFETCH_IN_PROGRESS.with(|pending| {
        pending.borrow_mut().insert(choice.key)
    });
    if !should_start {
        return;
    }

    let count = PREFETCH_QUEUE_CAPACITY - queued;
    wasm_bindgen_futures::spawn_local(async move {
        let started_at = high_resolution_now();
        let result = generate_many_via_worker(choice, count, None).await;
        let elapsed_ms = (high_resolution_now() - started_at).max(0.0);

        match result {
            Ok(scrambles) => {
                let generated = scrambles.len();
                SCRAMBLE_QUEUES.with(|queues| {
                    queues.borrow_mut().entry(choice.key).or_default().extend(scrambles);
                });
                let queue_len = SCRAMBLE_QUEUES.with(|queues| {
                    queues.borrow().get(choice.key).map_or(0, VecDeque::len)
                });
                web_sys::console::info_1(&JsValue::from_str(&format!(
                    "[sora Scramble][INFO] 先行生成完了: puzzle={}, generated={}, elapsed_ms={:.3}, queue={}/{}",
                    choice.key, generated, elapsed_ms, queue_len, PREFETCH_QUEUE_CAPACITY
                )));
                SCRAMBLE_PREFETCH_IN_PROGRESS.with(|pending| {
                    pending.borrow_mut().remove(choice.key);
                });
                if queue_len < PREFETCH_QUEUE_CAPACITY {
                    start_prefetch(choice);
                }
            }
            Err(error) => {
                SCRAMBLE_PREFETCH_IN_PROGRESS.with(|pending| {
                    pending.borrow_mut().remove(choice.key);
                });
                web_sys::console::warn_1(&JsValue::from_str(&format!(
                    "[sora Scramble][WARN] 先行生成に失敗しました: puzzle={}, error={}",
                    choice.key, error
                )));
            }
        }
    });
}

/// Generates the first timer scramble after site startup, then warms its queue.
pub async fn generate_initial(choice: PuzzleChoice) -> Result<String, String> {
    let started_at = high_resolution_now();
    let scramble = generate_one(choice).await?;
    let elapsed_ms = (high_resolution_now() - started_at).max(0.0);
    web_sys::console::info_1(&JsValue::from_str(&format!(
        "[sora Scramble][INFO] 初回生成完了: puzzle={}, elapsed_ms={:.3}",
        choice.key, elapsed_ms
    )));
    start_prefetch(choice);
    Ok(scramble)
}

/// Returns a ready scramble when available; otherwise generates one on demand.
pub async fn generate_next(choice: PuzzleChoice) -> Result<String, String> {
    let cache_started_at = high_resolution_now();
    let cached = SCRAMBLE_QUEUES.with(|queues| {
        queues.borrow_mut().get_mut(choice.key).and_then(VecDeque::pop_front)
    });
    let cache_elapsed_ms = (high_resolution_now() - cache_started_at).max(0.0);

    if let Some(scramble) = cached {
        web_sys::console::info_1(&JsValue::from_str(&format!(
            "[sora Scramble][INFO] キュー取得: puzzle={}, elapsed_ms={:.3}, target_ms=0.100, target_met={}",
            choice.key, cache_elapsed_ms, cache_elapsed_ms <= 0.1
        )));
        start_prefetch(choice);
        return Ok(scramble);
    }

    web_sys::console::info_1(&JsValue::from_str(&format!(
        "[sora Scramble][INFO] キュー枯渇: puzzle={}, cache_lookup_ms={:.3}; オンデマンド生成へ移行",
        choice.key, cache_elapsed_ms
    )));
    let started_at = high_resolution_now();
    let scramble = generate_one(choice).await?;
    let elapsed_ms = (high_resolution_now() - started_at).max(0.0);
    web_sys::console::info_1(&JsValue::from_str(&format!(
        "[sora Scramble][INFO] オンデマンド生成完了: puzzle={}, elapsed_ms={:.3}",
        choice.key, elapsed_ms
    )));
    start_prefetch(choice);
    Ok(scramble)
}

/// Generates a batch through the Worker only; prefetch must never block the UI
/// by falling back to synchronous main-thread generation.
async fn generate_many_via_worker(
    choice: PuzzleChoice,
    count: usize,
    seed: Option<&str>,
) -> Result<Vec<String>, String> {
    let promise = generate_scrambles_in_worker(choice.key, count as u32, seed.unwrap_or(""))
        .map_err(|error| format!("Workerを起動できません: {error:?}"))?;
    let value = JsFuture::from(promise)
        .await
        .map_err(|error| {
            let message = error
                .as_string()
                .or_else(|| {
                    Reflect::get(&error, &JsValue::from_str("message"))
                        .ok()
                        .and_then(|value| value.as_string())
                })
                .unwrap_or_else(|| format!("{error:?}"));
            format!("Worker実行エラー: {message}")
        })?;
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

/// Generates a single scramble, preferring a dedicated Web Worker.
pub async fn generate_one(choice: PuzzleChoice) -> Result<String, String> {
    let generated = generate_many(choice, 1, None).await?;
    generated
        .into_iter()
        .next()
        .ok_or_else(|| "スクランブル生成結果が空でした".to_string())
}

/// Generates a batch in a Worker, falling back to the local WASM runtime for ordinary
/// Worker startup/runtime errors. Timeouts do not fall back because synchronous generation
/// on the page thread could freeze timer interaction.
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

    let generation_started_at = high_resolution_now();
    let worker_result = generate_many_via_worker(choice, count, seed).await;

    match worker_result {
        Ok(scrambles) => {
            let elapsed_ms = (high_resolution_now() - generation_started_at).max(0.0);
            let scrambles_per_second = if elapsed_ms > 0.0 {
                scrambles.len() as f64 * 1000.0 / elapsed_ms
            } else {
                0.0
            };
            web_sys::console::info_1(&JsValue::from_str(&format!(
                "[sora Scramble][INFO] 生成速度: method=Worker, puzzle={}, generated={}, elapsed_ms={:.3}, speed={:.2} scrambles/sec",
                choice.key,
                scrambles.len(),
                elapsed_ms,
                scrambles_per_second
            )));
            Ok(scrambles)
        }
        Err(worker_error) => {
            if worker_error.contains("SORA_SCRAMBLE_WORKER_TIMEOUT") {
                web_sys::console::error_1(&JsValue::from_str(&format!(
                    "[sora Scramble][ERROR] Workerがタイムアウトしたため、メインスレッドでは再試行しません: puzzle={}, count={}, error={worker_error}",
                    choice.key, count
                )));
                return Err(
                    "スクランブル生成Workerが180秒以内に応答しませんでした。ページを再読み込みして再試行してください。"
                        .to_string(),
                );
            }

            web_sys::console::warn_1(&JsValue::from_str(&format!(
                "[sora Scramble][WARN] Worker生成に失敗しました。メインスレッドで再試行します: puzzle={}, count={}, error={worker_error}",
                choice.key, count
            )));

            let local_result = match seed {
                Some(seed) => crate::scramble::generate_seeded_many(choice, seed, count),
                None => crate::scramble::generate_many(choice, count),
            };

            match local_result {
                Ok(scrambles) => {
                    let elapsed_ms = (high_resolution_now() - generation_started_at).max(0.0);
                    let scrambles_per_second = if elapsed_ms > 0.0 {
                        scrambles.len() as f64 * 1000.0 / elapsed_ms
                    } else {
                        0.0
                    };
                    web_sys::console::info_1(&JsValue::from_str(&format!(
                        "[sora Scramble][INFO] 生成速度: method=MainThreadFallback, puzzle={}, generated={}, elapsed_ms={:.3}, speed={:.2} scrambles/sec",
                        choice.key,
                        scrambles.len(),
                        elapsed_ms,
                        scrambles_per_second
                    )));
                    Ok(scrambles)
                }
                Err(local_error) => {
                    web_sys::console::error_1(&JsValue::from_str(&format!(
                        "[sora Scramble][ERROR] Worker生成とメインスレッド生成の両方に失敗しました: worker={worker_error}; local={local_error}"
                    )));
                    Err(format!(
                        "Worker生成エラー: {worker_error}。ローカル生成エラー: {local_error}"
                    ))
                }
            }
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
    let request_id = id
        .as_f64()
        .map(|value| (value as u64).to_string())
        .unwrap_or_else(|| "unknown".to_string());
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
    let started_at = high_resolution_now();

    web_sys::console::info_1(&JsValue::from_str(&format!(
        "[sora Worker][INFO] Rust処理を開始しました: request_id={}, puzzle={}, count={}, seeded={}",
        request_id,
        puzzle_key,
        count,
        !seed.is_empty()
    )));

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
        let result_count = scrambles.len();
        serde_json::to_string(&scrambles)
            .map(|json| (json, result_count))
            .map_err(|error| format!("JSON変換に失敗しました: {error}"))
    }) {
        Ok((json, result_count)) => {
            web_sys::console::info_1(&JsValue::from_str(&format!(
                "[sora Worker][INFO] Rust生成が完了しました: request_id={}, generated={}, elapsed_ms={:.3}",
                request_id,
                result_count,
                high_resolution_now() - started_at
            )));
            let _ = set_response_field(&response, "ok", &JsValue::TRUE);
            let _ = set_response_field(&response, "json", &JsValue::from_str(&json));
        }
        Err(error) => {
            web_sys::console::error_1(&JsValue::from_str(&format!(
                "[sora Worker][ERROR] Rust生成に失敗しました: request_id={}, puzzle={}, count={}, elapsed_ms={:.3}, error={}",
                request_id,
                puzzle_key,
                count,
                high_resolution_now() - started_at,
                error
            )));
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

/// Initializes the selected puzzle's lookup tables before its first scramble request.
#[wasm_bindgen]
pub fn sora_initialize_scramble_worker(puzzle_key: &str) -> Result<(), JsValue> {
    let _scope = worker_scope()?;
    let started_at = high_resolution_now();

    match puzzle_key {
        "333" | "333oh" | "333ni" | "333fm" => tnoodle::min2phase::Search::init(),
        "444" | "444ni" => tnoodle::threephase::Search::init(),
        "222" => {
            let _ = tnoodle::puzzle::two_by_two::move_tables();
        }
        "pyram" => {
            let _ = tnoodle::puzzle::pyraminx_coords::move_tables();
        }
        "skewb" => tnoodle::puzzle::SkewbSolver::init(),
        "sq1" => tnoodle::sq12phase::Search::init(),
        "fto" => tnoodle::fto3phase::Search::init(),
        _ => {}
    }

    let elapsed_ms = (high_resolution_now() - started_at).max(0.0);
    web_sys::console::info_1(&JsValue::from_str(&format!(
        "[sora Worker][INFO] パズル探索テーブルの先行初期化が完了しました: puzzle={}, elapsed_ms={:.3}",
        puzzle_key, elapsed_ms
    )));
    web_sys::console::info_1(&JsValue::from_str(
        "[sora Worker][INFO] Rust Workerの初期化が完了しました"
    ));
    Ok(())
}
