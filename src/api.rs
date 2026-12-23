use crate::scramble::{self, PUZZLES};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn sora_generate_scrambles(puzzle_key: &str, count: u32) -> Result<String, JsValue> {
    let choice = PUZZLES
        .iter()
        .copied()
        .find(|puzzle| puzzle.key == puzzle_key)
        .ok_or_else(|| JsValue::from_str("未対応のパズル形式です。"))?;

    let generated = scramble::generate_many(choice, count as usize)
        .map_err(|error| JsValue::from_str(&error))?;

    serde_json::to_string(&generated)
        .map_err(|error| JsValue::from_str(&format!("JSON変換に失敗しました: {error}")))
}
