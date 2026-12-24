use std::cell::RefCell;

use crate::scramble::{self, PUZZLES};
use js_sys::{JSON, Object, Reflect};
use wasm_bindgen::{closure::Closure, prelude::*};

type GenerateClosure = Closure<dyn FnMut(String, u32) -> Result<JsValue, JsValue>>;
type GenerateSeededClosure = Closure<dyn FnMut(String, String, u32) -> Result<JsValue, JsValue>>;
type DrawClosure = Closure<dyn FnMut(String, String) -> Result<String, JsValue>>;
type ValidateClosure = Closure<dyn FnMut(String, String) -> Result<bool, JsValue>>;

struct GlobalApiClosures {
    _generate: GenerateClosure,
    _generate_seeded: GenerateSeededClosure,
    _draw: DrawClosure,
    _validate: ValidateClosure,
}

thread_local! {
    static GLOBAL_API_CLOSURES: RefCell<Option<GlobalApiClosures>> = RefCell::new(None);
}

#[wasm_bindgen]
pub fn sora_generate_scrambles(puzzle_key: &str, count: u32) -> Result<String, JsValue> {
    let choice = PUZZLES.iter().copied()
        .find(|puzzle| puzzle.key == puzzle_key)
        .ok_or_else(|| JsValue::from_str("未対応のパズル形式です。"))?;
    let generated = scramble::generate_many(choice, count as usize)
        .map_err(|error| JsValue::from_str(&error))?;
    serde_json::to_string(&generated)
        .map_err(|error| JsValue::from_str(&format!("JSON変換に失敗しました: {error}")))
}

#[wasm_bindgen]
pub fn sora_generate_seeded_scrambles(
    puzzle_key: &str,
    seed: &str,
    count: u32,
) -> Result<String, JsValue> {
    let choice = PUZZLES.iter().copied()
        .find(|puzzle| puzzle.key == puzzle_key)
        .ok_or_else(|| JsValue::from_str("未対応のパズル形式です。"))?;
    let generated = scramble::generate_seeded_many(choice, seed, count as usize)
        .map_err(|error| JsValue::from_str(&error))?;
    serde_json::to_string(&generated)
        .map_err(|error| JsValue::from_str(&format!("JSON変換に失敗しました: {error}")))
}

#[wasm_bindgen]
pub fn sora_draw_scramble_svg(puzzle_key: &str, scramble_text: &str) -> Result<String, JsValue> {
    let choice = PUZZLES.iter().copied()
        .find(|puzzle| puzzle.key == puzzle_key)
        .ok_or_else(|| JsValue::from_str("未対応のパズル形式です。"))?;
    scramble::draw_svg(choice, scramble_text)
        .map_err(|error| JsValue::from_str(&error))
}

#[wasm_bindgen]
pub fn sora_validate_scramble(puzzle_key: &str, scramble_text: &str) -> Result<bool, JsValue> {
    let choice = PUZZLES.iter().copied()
        .find(|puzzle| puzzle.key == puzzle_key)
        .ok_or_else(|| JsValue::from_str("未対応のパズル形式です。"))?;
    scramble::validate_scramble(choice, scramble_text)
        .map(|()| true)
        .map_err(|error| JsValue::from_str(&error))
}

#[wasm_bindgen]
pub fn sora_supported_puzzles_json() -> Result<String, JsValue> {
    let puzzles: Vec<serde_json::Value> = PUZZLES.iter().map(|puzzle| {
        serde_json::json!({
            "key": puzzle.key,
            "label": puzzle.label,
            "family": puzzle.family
        })
    }).collect();
    serde_json::to_string(&puzzles)
        .map_err(|error| JsValue::from_str(&format!("JSON変換に失敗しました: {error}")))
}

pub fn install_global_api() {
    let Some(window) = web_sys::window() else { return; };
    GLOBAL_API_CLOSURES.with(|stored| {
        if stored.borrow().is_some() { return; }

        let generate = Closure::wrap(Box::new(
            |puzzle_key: String, count: u32| -> Result<JsValue, JsValue> {
                JSON::parse(&sora_generate_scrambles(&puzzle_key, count)?)
            }
        ) as Box<dyn FnMut(String, u32) -> Result<JsValue, JsValue>>);

        let draw = Closure::wrap(Box::new(
            |puzzle_key: String, scramble_text: String| -> Result<String, JsValue> {
                sora_draw_scramble_svg(&puzzle_key, &scramble_text)
            }
        ) as Box<dyn FnMut(String, String) -> Result<String, JsValue>>);

        let validate = Closure::wrap(Box::new(
            |puzzle_key: String, scramble_text: String| -> Result<bool, JsValue> {
                sora_validate_scramble(&puzzle_key, &scramble_text)
            }
        ) as Box<dyn FnMut(String, String) -> Result<bool, JsValue>>);

        let generate_seeded = Closure::wrap(Box::new(
            |puzzle_key: String, seed: String, count: u32| -> Result<JsValue, JsValue> {
                JSON::parse(&sora_generate_seeded_scrambles(&puzzle_key, &seed, count)?)
            }
        ) as Box<dyn FnMut(String, String, u32) -> Result<JsValue, JsValue>>);

        let supported_json = match sora_supported_puzzles_json() {
            Ok(json) => json,
            Err(error) => { web_sys::console::error_1(&error); return; }
        };
        let supported_puzzles = match JSON::parse(&supported_json) {
            Ok(value) => value,
            Err(error) => { web_sys::console::error_1(&error); return; }
        };
        let api = Object::new();
        let generate_set = Reflect::set(&api, &JsValue::from_str("generateScrambles"), generate.as_ref());
        let draw_set = Reflect::set(&api, &JsValue::from_str("drawScrambleSvg"), draw.as_ref());
        let validate_set = Reflect::set(&api, &JsValue::from_str("validateScramble"), validate.as_ref());
        let seeded_set = Reflect::set(&api, &JsValue::from_str("generateSeededScrambles"), generate_seeded.as_ref());
        let puzzles_set = Reflect::set(&api, &JsValue::from_str("supportedPuzzles"), &supported_puzzles);
        let version_set = Reflect::set(&api, &JsValue::from_str("apiVersion"), &JsValue::from_str("1"));
        if generate_set.is_ok() && draw_set.is_ok() && validate_set.is_ok() && seeded_set.is_ok() && puzzles_set.is_ok() && version_set.is_ok()
            && Reflect::set(&window, &JsValue::from_str("sora"), &api).is_ok()
        {
            *stored.borrow_mut() = Some(GlobalApiClosures { _generate: generate, _generate_seeded: generate_seeded, _draw: draw, _validate: validate });
        }
    });
}
