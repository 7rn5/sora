let wasmModulePromise;
const initializedPuzzleKeys = new Set();

function initializePuzzle(module, puzzleKey) {
    if (initializedPuzzleKeys.has(puzzleKey)) return;
    module.sora_initialize_scramble_worker(puzzleKey);
    initializedPuzzleKeys.add(puzzleKey);
}

self.addEventListener("message", async event => {
    const data = event.data || {};
    console.debug("[sora Worker][DEBUG] bootstrapがリクエストを受信しました:", {
        requestId: data.id,
        puzzleKey: data.puzzleKey,
        count: data.count
    });
    try {
        if (!wasmModulePromise) {
            if (typeof data.wasmModuleUrl !== "string" || data.wasmModuleUrl.length === 0) {
                throw new Error("WASMモジュールのURLがWorkerに渡されていません");
            }
            if (typeof data.wasmUrl !== "string" || data.wasmUrl.length === 0) {
                throw new Error("WASMバイナリのURLがWorkerに渡されていません");
            }

            const bootstrapStartedAt = performance.now();
            const moduleLoadStartedAt = performance.now();
            console.info("[sora Worker][INFO] WASMモジュールの読み込みを開始します:", data.wasmModuleUrl);
            wasmModulePromise = import(data.wasmModuleUrl).then(async module => {
                console.info("[sora Worker][INFO] WASMモジュール読み込み時間:", {
                    elapsedMs: Number((performance.now() - moduleLoadStartedAt).toFixed(3))
                });
                if (typeof module.default !== "function") {
                    throw new Error("WASMモジュールに初期化関数がありません");
                }
                const wasmInitStartedAt = performance.now();
                console.debug("[sora Worker][DEBUG] WASM初期化を開始します");
                await module.default(data.wasmUrl);
                console.info("[sora Worker][INFO] WASM初期化時間:", {
                    elapsedMs: Number((performance.now() - wasmInitStartedAt).toFixed(3))
                });
                initializePuzzle(module, data.puzzleKey);
                console.info("[sora Worker][INFO] Rust Worker初期化が完了しました", {
                    totalElapsedMs: Number((performance.now() - bootstrapStartedAt).toFixed(3))
                });

                if (data.kind === "initialize") {
                    self.postMessage({ id: data.id, ok: true, json: "[]" });
                } else {
                    module.sora_handle_scramble_message(data);
                }
                return module;
            }).catch(error => {
                console.error("[sora Worker][ERROR] WASMモジュールの読み込み・初期化に失敗しました:", error);
                wasmModulePromise = undefined;
                throw error;
            });
            await wasmModulePromise;
            return;
        }

        const module = await wasmModulePromise;
        initializePuzzle(module, data.puzzleKey);
        if (data.kind === "initialize") {
            self.postMessage({ id: data.id, ok: true, json: "[]" });
        } else {
            module.sora_handle_scramble_message(data);
        }
    } catch (error) {
        console.error("[sora Worker][ERROR] bootstrap処理に失敗しました:", {
            requestId: data.id,
            error
        });
        self.postMessage({
            id: data.id,
            ok: false,
            error: error instanceof Error
                ? (error.stack || error.message)
                : String(error),
        });
    }
});
