use crate::preferences::{Preferences, TimerElementPosition};
use js_sys::Array;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::{
    CssStyleDeclaration, Document, DomRect, Event, HtmlElement, MutationObserver,
    MutationObserverInit, Node, ResizeObserver, VisualViewport, Window,
};

pub(super) struct TimerAreaObserver {
    resize_observer: Option<ResizeObserver>,
    _resize_callback: Closure<dyn FnMut(Array)>,
    mutation_observer: Option<MutationObserver>,
    _mutation_callback: Closure<dyn FnMut(Array)>,
    window: Window,
    window_resize_callback: Closure<dyn FnMut(Event)>,
    visual_viewport: Option<VisualViewport>,
    visual_viewport_resize_callback: Option<Closure<dyn FnMut(Event)>>,
}

impl TimerAreaObserver {
    pub(super) fn install() -> Result<Self, JsValue> {
        let window = web_sys::window()
            .ok_or_else(|| JsValue::from_str("window is unavailable"))?;
        let document = window
            .document()
            .ok_or_else(|| JsValue::from_str("document is unavailable"))?;
        let _app_shell = document
            .query_selector(".app-shell")?
            .ok_or_else(|| JsValue::from_str(".app-shell was not mounted"))?;
        let main_content = document
            .query_selector(".main-content")?
            .ok_or_else(|| JsValue::from_str(".main-content was not mounted"))?;

        let resize_observer_slot = Rc::new(RefCell::new(None::<ResizeObserver>));
        let resize_callback = Closure::wrap(Box::new(move |_entries: Array| {
            refresh_timer_area_metrics();
        }) as Box<dyn FnMut(Array)>);

        let resize_observer = match ResizeObserver::new(resize_callback.as_ref().unchecked_ref()) {
            Ok(observer) => {
                *resize_observer_slot.borrow_mut() = Some(observer.clone());
                observe_layout_targets(&observer, &document);
                Some(observer)
            }
            Err(error) => {
                web_sys::console::warn_1(&error);
                None
            }
        };

        let mutation_document = document.clone();
        let mutation_resize_slot = resize_observer_slot.clone();
        let mutation_callback = Closure::wrap(Box::new(move |_records: Array| {
            if let Some(observer) = mutation_resize_slot.borrow().as_ref() {
                observe_layout_targets(observer, &mutation_document);
            }
            refresh_timer_area_metrics();
        }) as Box<dyn FnMut(Array)>);

        let mutation_observer = match MutationObserver::new(mutation_callback.as_ref().unchecked_ref()) {
            Ok(observer) => {
                let options = MutationObserverInit::new();
                options.set_child_list(true);
                options.set_subtree(true);
                let main_content_node: &Node = main_content.unchecked_ref();
                match observer.observe_with_options(main_content_node, &options) {
                    Ok(()) => Some(observer),
                    Err(error) => {
                        web_sys::console::warn_1(&error);
                        observer.disconnect();
                        None
                    }
                }
            }
            Err(error) => {
                web_sys::console::warn_1(&error);
                None
            }
        };

        let window_resize_callback = Closure::wrap(Box::new(move |_event: Event| {
            refresh_timer_area_metrics();
        }) as Box<dyn FnMut(Event)>);
        let window_resize_listener = window_resize_callback.as_ref().unchecked_ref();
        if resize_observer.is_none() {
            if let Err(error) = window.add_event_listener_with_callback("resize", window_resize_listener) {
                web_sys::console::warn_1(&error);
            }
            if let Err(error) = window.add_event_listener_with_callback("orientationchange", window_resize_listener) {
                web_sys::console::warn_1(&error);
            }
        }

        let visual_viewport = window.visual_viewport();
        let visual_viewport_resize_callback = visual_viewport.as_ref().and_then(|viewport| {
            let callback = Closure::wrap(Box::new(move |_event: Event| {
                refresh_timer_area_metrics();
            }) as Box<dyn FnMut(Event)>);
            if let Err(error) = viewport.add_event_listener_with_callback(
                "resize",
                callback.as_ref().unchecked_ref(),
            ) {
                web_sys::console::warn_1(&error);
                None
            } else {
                Some(callback)
            }
        });

        refresh_timer_area_metrics();

        Ok(Self {
            resize_observer,
            _resize_callback: resize_callback,
            mutation_observer,
            _mutation_callback: mutation_callback,
            window,
            window_resize_callback,
            visual_viewport,
            visual_viewport_resize_callback,
        })
    }
}

impl Drop for TimerAreaObserver {
    fn drop(&mut self) {
        if let Some(observer) = &self.resize_observer {
            observer.disconnect();
        }
        if let Some(observer) = &self.mutation_observer {
            observer.disconnect();
        }

        let callback = self.window_resize_callback.as_ref().unchecked_ref();
        let _ = self.window.remove_event_listener_with_callback("resize", callback);
        let _ = self.window.remove_event_listener_with_callback("orientationchange", callback);

        if let (Some(viewport), Some(callback)) = (
            self.visual_viewport.as_ref(),
            self.visual_viewport_resize_callback.as_ref(),
        ) {
            let _ = viewport.remove_event_listener_with_callback(
                "resize",
                callback.as_ref().unchecked_ref(),
            );
        }
    }
}

fn observe_layout_targets(observer: &ResizeObserver, document: &Document) {
    for selector in [
        ".app-shell",
        ".topbar",
        ".workspace",
        ".left-rail",
        ".main-content",
        ".mobile-bottom-nav",
    ] {
        if let Ok(Some(element)) = document.query_selector(selector) {
            observer.observe(&element);
        }
    }
}

fn read_rect(document: &Document, selector: &str) -> Option<DomRect> {
    document
        .query_selector(selector)
        .ok()
        .flatten()
        .map(|element| element.get_bounding_client_rect())
}

fn visible_height(rect: Option<&DomRect>) -> f64 {
    rect.filter(|rect| rect.width() > 0.5 && rect.height() > 0.5)
        .map(DomRect::height)
        .unwrap_or(0.0)
}

fn visible_width(rect: Option<&DomRect>) -> f64 {
    rect.filter(|rect| rect.width() > 0.5 && rect.height() > 0.5)
        .map(DomRect::width)
        .unwrap_or(0.0)
}

fn set_css_value(style: &CssStyleDeclaration, property: &str, value: String) {
    if style
        .get_property_value(property)
        .map(|current| current != value)
        .unwrap_or(true)
    {
        if let Err(error) = style.set_property(property, &value) {
            web_sys::console::warn_1(&error);
        }
    }
}

fn set_css_px(style: &CssStyleDeclaration, property: &str, value: f64) {
    set_css_value(style, property, format!("{:.2}px", value.max(0.0)));
}

fn refresh_timer_area_metrics() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let Ok(Some(root_element)) = document.query_selector(".app-shell") else {
        return;
    };
    let Ok(root) = root_element.dyn_into::<HtmlElement>() else {
        return;
    };

    let app_rect = root.get_bounding_client_rect();
    let topbar_rect = read_rect(&document, ".topbar");
    let workspace_rect = read_rect(&document, ".workspace");
    let sidebar_rect = read_rect(&document, ".left-rail");
    let main_rect = read_rect(&document, ".main-content");
    let footer_rect = read_rect(&document, ".mobile-bottom-nav");
    let timer_rect = read_rect(&document, ".timer-stage");

    let header_height = visible_height(topbar_rect.as_ref());
    let footer_height = visible_height(footer_rect.as_ref());
    let sidebar_width = visible_width(sidebar_rect.as_ref());
    let main_left = main_rect
        .as_ref()
        .map(|rect| rect.left() - app_rect.left())
        .unwrap_or(0.0);
    let main_top = main_rect
        .as_ref()
        .map(|rect| rect.top() - app_rect.top())
        .unwrap_or(0.0);
    let main_width = main_rect.as_ref().map(DomRect::width).unwrap_or(0.0);
    let main_height = main_rect.as_ref().map(DomRect::height).unwrap_or(0.0);
    let workspace_top = workspace_rect
        .as_ref()
        .map(|rect| rect.top() - app_rect.top())
        .unwrap_or(header_height);

    let (area_left, area_top, area_right, area_bottom, area_width, area_height) =
        if let Some(rect) = timer_rect.as_ref().filter(|rect| rect.width() > 0.5 && rect.height() > 0.5) {
            (
                rect.left() - app_rect.left(),
                rect.top() - app_rect.top(),
                app_rect.right() - rect.right(),
                app_rect.bottom() - rect.bottom(),
                rect.width(),
                rect.height(),
            )
        } else {
            (0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        };

    let root_style = root.style();
    set_css_px(&root_style, "--sora-viewport-width", app_rect.width());
    set_css_px(&root_style, "--sora-viewport-height", app_rect.height());
    set_css_px(&root_style, "--sora-header-height", header_height);
    set_css_px(&root_style, "--sora-footer-height", footer_height);
    set_css_px(&root_style, "--sora-sidebar-width", sidebar_width);
    set_css_px(&root_style, "--sora-workspace-top", workspace_top);
    set_css_px(&root_style, "--sora-main-left", main_left);
    set_css_px(&root_style, "--sora-main-top", main_top);
    set_css_px(&root_style, "--sora-main-width", main_width);
    set_css_px(&root_style, "--sora-main-height", main_height);
    set_css_px(&root_style, "--sora-timer-area-left", area_left);
    set_css_px(&root_style, "--sora-timer-area-top", area_top);
    set_css_px(&root_style, "--sora-timer-area-right", area_right);
    set_css_px(&root_style, "--sora-timer-area-bottom", area_bottom);
    set_css_px(&root_style, "--sora-timer-area-width", area_width);
    set_css_px(&root_style, "--sora-timer-area-height", area_height);
    set_css_value(
        &root_style,
        "--sora-timer-area-ratio",
        if area_height > 0.5 {
            format!("{:.5}", area_width / area_height)
        } else {
            "0".to_string()
        },
    );

    if let Ok(Some(stage_element)) = document.query_selector(".timer-stage") {
        if let Ok(stage) = stage_element.dyn_into::<HtmlElement>() {
            let stage_style = stage.style();
            set_css_px(&stage_style, "--sora-measured-area-width", area_width);
            set_css_px(&stage_style, "--sora-measured-area-height", area_height);

            if area_width > 0.5 && area_height > 0.5 {
                // Scale by the actual stage rectangle, not by the browser viewport.
                // The height cap prevents oversized digits in short landscape windows.
                let display_size = (area_width * 0.18)
                    .min(area_height * 0.32)
                    .clamp(32.0, 220.0);
                set_css_px(&stage_style, "--timer-display-size", display_size);
            }
        }
    }

    if let Some(viewport) = window.visual_viewport() {
        set_css_px(&root_style, "--sora-visual-viewport-width", viewport.width());
        set_css_px(&root_style, "--sora-visual-viewport-height", viewport.height());
    }
}

fn timer_layout_anchor_style(position: TimerElementPosition) -> String {
    let x = position.x.min(100);
    let y = position.y.min(100);
    let (horizontal_side, horizontal_value, horizontal_transform) = if x == 50 {
        ("left", 50, "-50%")
    } else if x < 50 {
        ("left", x, "0%")
    } else {
        ("right", 100 - x, "0%")
    };
    let (vertical_side, vertical_value, vertical_transform) = if y == 50 {
        ("top", 50, "-50%")
    } else if y < 50 {
        ("top", y, "0%")
    } else {
        ("bottom", 100 - y, "0%")
    };
    format!("{horizontal_side}:{horizontal_value}%;{vertical_side}:{vertical_value}%;transform:translate({horizontal_transform},{vertical_transform});")
}

pub(super) fn timer_layout_style(preferences: &Preferences, key: &str) -> String {
    let fallback = TimerElementPosition { x: 50, y: 50 };
    let position = preferences.timer_layout.positions.get(key).copied().unwrap_or(fallback);
    timer_layout_anchor_style(position)
}

pub(super) fn timer_layout_preview_style(positions: &BTreeMap<String, TimerElementPosition>, key: &str) -> String {
    let fallback = TimerElementPosition { x: 50, y: 50 };
    let position = positions.get(key).copied().unwrap_or(fallback);
    timer_layout_anchor_style(position)
}
