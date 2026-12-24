import init, {
    sora_generate_scrambles,
    sora_generate_seeded_scrambles,
} from "./sora.js";

const wasmReady = init();

/**
 * Handles one request after the module itself has been imported.
 * Keeping this function exported lets the classic bootstrap worker report
 * failures that happen while importing this module or initializing WASM.
 */
export async function handleScrambleMessage(data) {
    const { id, puzzleKey, count, seed } = data || {};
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
            error: error instanceof Error
                ? (error.stack || error.message)
                : String(error),
        });
    }
}
