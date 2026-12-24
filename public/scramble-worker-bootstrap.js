let modulePromise;

self.addEventListener("message", async event => {
    const data = event.data || {};
    try {
        modulePromise ??= import("./scramble-worker.js");
        const { handleScrambleMessage } = await modulePromise;
        await handleScrambleMessage(data);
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
