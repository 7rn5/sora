#[cfg(target_arch = "wasm32")]
fn main() {
    console_error_panic_hook::set_once();

    // The same WASM module is loaded by the dedicated scramble Worker.
    // Workers have no Window or DOM, so only initialize Leptos in the page.
    if web_sys::window().is_none() {
        return;
    }

    wasm_bindgen_futures::spawn_local(async {
        let (solves, preferences) = sora_core::storage::load_initial_data().await;
        let initial_puzzle = sora_core::scramble::PUZZLES
            .iter()
            .copied()
            .find(|puzzle| puzzle.key == preferences.active_puzzle_key)
            .unwrap_or(sora_core::scramble::PUZZLES[1]);
        sora_core::scramble_worker::start_worker_prewarm(initial_puzzle);
        leptos::mount::mount_to_body(move || {
            leptos::view! {
                <sora_core::app::App initial_solves=solves loaded_preferences=preferences />
            }
        });
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {}
