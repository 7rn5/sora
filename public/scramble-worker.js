import init, {
    sora_generate_scrambles,
    sora_generate_seeded_scrambles,
} from "./sora.js";

const wasmReady = init();

self.addEventListener("message", async event => {
    const { id, puzzleKey, count, seed } = event.data || {};
    try {
        await wasmReady;
        const json = typeof seed === "string" && seed.length > 0
            ? sora_generate_seeded_scrambles(puzzleKey, seed, count)
            : sora_generate_scrambles(puzzleKey, count);
        self.postMessage({ id, ok: true, json });
    } catch (error) {
        self.postMessage({
            id,
            ok: false,
            error: error instanceof Error ? error.message : String(error),
        });
    }
});
