let wasmModulePromise;

self.addEventListener("message", async event => {
    const data = event.data || {};
    try {
        if (!wasmModulePromise) {
            if (typeof data.wasmModuleUrl !== "string" || data.wasmModuleUrl.length === 0) {
                throw new Error("WASMモジュールのURLがWorkerに渡されていません");
            }

            wasmModulePromise = import(data.wasmModuleUrl).then(async module => {
                if (typeof module.default !== "function") {
                    throw new Error("WASMモジュールに初期化関数がありません");
                }
                await module.default();
                module.sora_initialize_scramble_worker();

                // The Rust listener is installed during this first message.
                // Forward this message explicitly because it may not receive
                // the event that caused the module to initialize.
                module.sora_handle_scramble_message(data);
                return module;
            }).catch(error => {
                wasmModulePromise = undefined;
                throw error;
            });
            await wasmModulePromise;
            return;
        }

        const module = await wasmModulePromise;
        module.sora_handle_scramble_message(data);
    } catch (error) {
        self.postMessage({
            id: data.id,
            ok: false,
            error: error instanceof Error
                ? (error.stack || error.message)
                : String(error),
        });
    }
});
