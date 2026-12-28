use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, PointerEvent};

#[component]
pub(super) fn MobileTabIcon(name: &'static str) -> impl IntoView {
    let icon = match name {
        "timer" => view! {
            <svg class="mobile-tab-svg mobile-tab-svg-timer" viewBox="0 0 24 24" aria-hidden="true">
                <circle cx="12" cy="13" r="8" fill="none" stroke="currentColor" stroke-width="2" />
                <path d="M9.5 2.5h5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
                <g class="mobile-tab-part mobile-tab-timer-hour">
                    <path d="M12 13V8.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
                </g>
                <g class="mobile-tab-part mobile-tab-timer-minute">
                    <path d="M12 13l3.5 2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
                </g>
                <circle cx="12" cy="13" r="1.15" fill="currentColor" />
            </svg>
        }.into_any(),
        "status" => view! {
            <svg class="mobile-tab-svg mobile-tab-svg-status" viewBox="0 0 24 24" aria-hidden="true">
                <rect class="mobile-tab-part mobile-tab-status-bar status-bar-1" x="5" y="13" width="3.5" height="6" rx="1.4" fill="currentColor" />
                <rect class="mobile-tab-part mobile-tab-status-bar status-bar-2" x="10.25" y="9" width="3.5" height="10" rx="1.4" fill="currentColor" />
                <rect class="mobile-tab-part mobile-tab-status-bar status-bar-3" x="15.5" y="5" width="3.5" height="14" rx="1.4" fill="currentColor" />
            </svg>
        }.into_any(),
        "practice" => view! {
            <svg class="mobile-tab-svg mobile-tab-svg-practice" viewBox="0 0 24 24" aria-hidden="true">
                <path class="mobile-tab-part mobile-tab-practice-line practice-line-1" d="M6 5h12" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" />
                <path class="mobile-tab-part mobile-tab-practice-line practice-line-2" d="M6 12h12" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" />
                <path class="mobile-tab-part mobile-tab-practice-line practice-line-3" d="M6 19h8" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" />
            </svg>
        }.into_any(),
        "tools" => view! {
            <svg class="mobile-tab-svg mobile-tab-svg-tools" viewBox="0 0 24 24" aria-hidden="true">
                <g class="mobile-tab-part mobile-tab-tools-wrench">
                    <path d="M14.5 6a5 5 0 0 0-6.8 6.8l-4.2 4.1a2 2 0 0 0 2.8 2.8l4.2-4.1A5 5 0 0 0 17.5 9l-3 3-3-3 3-3Z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" />
                </g>
            </svg>
        }.into_any(),
        "settings" => view! {
            <svg class="mobile-tab-svg mobile-tab-svg-settings" viewBox="0 0 24 24" aria-hidden="true">
                <path class="mobile-tab-part mobile-tab-settings-gear" d="M10 2.8h4l.7 2.4a7.7 7.7 0 0 1 1.8.8l2.3-1.1 2 3.5-1.8 1.7a7.7 7.7 0 0 1 0 2l1.8 1.7-2 3.5-2.3-1.1a7.7 7.7 0 0 1-1.8.8l-.7 2.4h-4l-.7-2.4a7.7 7.7 0 0 1-1.8-.8l-2.3 1.1-2-3.5L5 12.1a7.7 7.7 0 0 1 0-2L3.2 8.4l2-3.5 2.3 1.1a7.7 7.7 0 0 1 1.8-.8L10 2.8Z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" />
                <circle cx="12" cy="11.1" r="2.4" fill="none" stroke="currentColor" stroke-width="1.8" />
            </svg>
        }.into_any(),
        _ => view! {
            <svg class="mobile-tab-svg" viewBox="0 0 24 24" aria-hidden="true">
                <circle cx="12" cy="12" r="8" fill="none" stroke="currentColor" stroke-width="2" />
            </svg>
        }.into_any(),
    };
    icon
}

pub(super) fn mobile_nav_key_from_event(event: &PointerEvent) -> Option<String> {
    let mut target = event.target()?.dyn_into::<Element>().ok()?;
    for _ in 0..4 {
        if let Some(key) = target.get_attribute("data-nav-key") {
            return Some(key);
        }
        target = target.parent_element()?;
    }
    None
}

pub(super) fn mobile_nav_key_at_point(event: &PointerEvent) -> Option<String> {
    let document = web_sys::window()?.document()?;
    let nav = document.query_selector(".mobile-bottom-nav").ok()??;
    let nav_bounds = nav.get_bounding_client_rect();
    let nav_center_y = (nav_bounds.top() + nav_bounds.height() / 2.0) as f32;
    let mut target = document.element_from_point(event.client_x() as f32, nav_center_y)?;
    for _ in 0..5 {
        if let Some(key) = target.get_attribute("data-nav-key") {
            return Some(key);
        }
        target = target.parent_element()?;
    }
    None
}

