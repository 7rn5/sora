use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent};

/// Returns true when a keyboard shortcut should leave the focused control alone.
pub(super) fn is_interactive_target(event: &KeyboardEvent) -> bool {
    let Some(target) = event.target().and_then(|target| target.dyn_into::<Element>().ok()) else {
        return false;
    };

    target
        .closest(
            "input, textarea, select, button, a, [role='button'], [role='slider'], [role='spinbutton'], [role='textbox'], [role='combobox'], [role='menuitem'], [contenteditable]:not([contenteditable='false'])",
        )
        .ok()
        .flatten()
        .is_some()
}
