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
        leptos::mount::mount_to_body(move || {
            leptos::view! {
                <sora_core::app::App initial_solves=solves loaded_preferences=preferences />
            }
        });
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {}
