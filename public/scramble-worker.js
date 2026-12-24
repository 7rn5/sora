let wasmModulePromise;

async function loadSoraWasmModule(moduleUrl) {
    if (typeof moduleUrl !== "string" || moduleUrl.length === 0) {
        throw new Error("WASMモジュールのURLがWorkerに渡されていません");
    }

    wasmModulePromise ??= import(moduleUrl)
        .then(async module => {
            if (typeof module.default !== "function") {
                throw new Error("WASMモジュールに初期化関数がありません");
            }
            await module.default();
            return module;
        })
        .catch(error => {
            wasmModulePromise = undefined;
            throw error;
        });

    return wasmModulePromise;
}

/**
 * Loads the hash-addressed Trunk WASM module supplied by the main thread,
 * then handles one scramble generation request.
 */
export async function handleScrambleMessage(data) {
    const { id, puzzleKey, count, seed, wasmModuleUrl } = data || {};
    try {
        const wasm = await loadSoraWasmModule(wasmModuleUrl);
        const json = typeof seed === "string" && seed.length > 0
            ? wasm.sora_site_generate_seeded_scrambles(puzzleKey, seed, count)
            : wasm.sora_site_generate_scrambles(puzzleKey, count);
        self.postMessage({ id, ok: true, json });
    } catch (error) {
        self.postMessage({
            id,
            ok: false,
            error: error instanceof Error
                ? (error.stack || error.message)
                : String(error),
        });
    }
}
