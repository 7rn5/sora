use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent};

const INTERACTIVE_SELECTOR: &str = "input, textarea, select, button, a, [role='button'], [role='slider'], [role='spinbutton'], [role='textbox'], [role='combobox'], [role='menuitem'], [contenteditable]:not([contenteditable='false'])";

/// Returns true when a keyboard shortcut should leave the focused control alone.
pub(super) fn is_interactive_target(event: &KeyboardEvent) -> bool {
    event
        .target()
        .and_then(|target| target.dyn_into::<Element>().ok())
        .is_some_and(|target| is_interactive_element(&target))
}

/// Checks the target and its ancestors so nested icons and SVG elements inside controls
/// do not accidentally arm the timer.
pub(super) fn is_interactive_element(target: &Element) -> bool {
    target.closest(INTERACTIVE_SELECTOR).ok().flatten().is_some()
}
