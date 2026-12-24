use std::cell::RefCell;
use std::fmt;

use crate::scramble::{self, MAX_SCRAMBLE_BATCH_SIZE, PUZZLES};
use js_sys::{Object, Reflect, JSON};
use serde::{
    de::{self, SeqAccess, Visitor},
    Deserialize, Deserializer, Serialize,
};
use wasm_bindgen::{closure::Closure, prelude::*};

type GenerateClosure = Closure<dyn FnMut(String, u32) -> Result<JsValue, JsValue>>;
type GenerateSeededClosure = Closure<dyn FnMut(String, String, u32) -> Result<JsValue, JsValue>>;
type WorkerGenerateClosure = Closure<dyn FnMut(String, u32) -> Result<js_sys::Promise, JsValue>>;
type WorkerGenerateSeededClosure =
    Closure<dyn FnMut(String, String, u32) -> Result<js_sys::Promise, JsValue>>;
type DrawClosure = Closure<dyn FnMut(String, String) -> Result<String, JsValue>>;
type ValidateClosure = Closure<dyn FnMut(String, String) -> Result<bool, JsValue>>;
type ValidateManyClosure = Closure<dyn FnMut(String, js_sys::Array) -> Result<JsValue, JsValue>>;

/// A bounded JSON input batch. Limits are enforced while deserializing,
/// before allocating an unbounded vector of user-provided strings.
struct ScrambleBatch(Vec<String>);

impl<'de> Deserialize<'de> for ScrambleBatch {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct ScrambleBatchVisitor;

        impl<'de> Visitor<'de> for ScrambleBatchVisitor {
            type Value = ScrambleBatch;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(
                    formatter,
                    "an array containing 1 to {} scramble strings",
                    MAX_SCRAMBLE_BATCH_SIZE
                )
            }

            fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let mut scrambles = Vec::with_capacity(
                    sequence.size_hint().unwrap_or(0).min(MAX_SCRAMBLE_BATCH_SIZE),
                );

                while let Some(scramble) = sequence.next_element::<String>()? {
                    if scrambles.len() == MAX_SCRAMBLE_BATCH_SIZE {
                        return Err(de::Error::custom(format!(
                            "検証数は1〜{}の範囲で指定してください。",
                            MAX_SCRAMBLE_BATCH_SIZE
                        )));
                    }
                    if scramble.chars().count() > 4_096 {
                        return Err(de::Error::custom(
                            "スクランブルは4,096文字以内で入力してください。",
                        ));
                    }
                    scrambles.push(scramble);
                }

                if scrambles.is_empty() {
                    return Err(de::Error::custom("スクランブル一覧を1件以上指定してください。"));
                }

                Ok(ScrambleBatch(scrambles))
            }
        }

        deserializer.deserialize_seq(ScrambleBatchVisitor)
    }
}

struct GlobalApiClosures {
    _generate: GenerateClosure,
    _generate_seeded: GenerateSeededClosure,
    _generate_async: WorkerGenerateClosure,
    _generate_seeded_async: WorkerGenerateSeededClosure,
    _draw: DrawClosure,
    _validate: ValidateClosure,
    _validate_many: ValidateManyClosure,
}

thread_local! {
    static GLOBAL_API_CLOSURES: RefCell<Option<GlobalApiClosures>> = RefCell::new(None);
}

fn log_api_result<T>(operation: &str, result: Result<T, JsValue>) -> Result<T, JsValue> {
    if let Err(error) = &result {
        web_sys::console::error_2(
            &JsValue::from_str(&format!("[sora API] {operation} failed:")),
            error,
        );
    }
    result
}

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

#[wasm_bindgen]
pub fn sora_generate_seeded_scrambles(
    puzzle_key: &str,
    seed: &str,
    count: u32,
) -> Result<String, JsValue> {
    let choice = PUZZLES
        .iter()
        .copied()
        .find(|puzzle| puzzle.key == puzzle_key)
        .ok_or_else(|| JsValue::from_str("未対応のパズル形式です。"))?;
    let generated = scramble::generate_seeded_many(choice, seed, count as usize)
        .map_err(|error| JsValue::from_str(&error))?;
    serde_json::to_string(&generated)
        .map_err(|error| JsValue::from_str(&format!("JSON変換に失敗しました: {error}")))
}

#[wasm_bindgen]
pub fn sora_draw_scramble_svg(puzzle_key: &str, scramble_text: &str) -> Result<String, JsValue> {
    let choice = PUZZLES
        .iter()
        .copied()
        .find(|puzzle| puzzle.key == puzzle_key)
        .ok_or_else(|| JsValue::from_str("未対応のパズル形式です。"))?;
    scramble::draw_svg(choice, scramble_text).map_err(|error| JsValue::from_str(&error))
}

#[wasm_bindgen]
pub fn sora_validate_scramble(puzzle_key: &str, scramble_text: &str) -> Result<bool, JsValue> {
    let choice = PUZZLES
        .iter()
        .copied()
        .find(|puzzle| puzzle.key == puzzle_key)
        .ok_or_else(|| JsValue::from_str("未対応のパズル形式です。"))?;
    scramble::validate_scramble(choice, scramble_text)
        .map(|()| true)
        .map_err(|error| JsValue::from_str(&error))
}

#[derive(Serialize)]
struct ApiScrambleValidation {
    valid: bool,
    error: Option<String>,
}

#[wasm_bindgen]
pub fn sora_validate_scrambles(puzzle_key: &str, scrambles_json: &str) -> Result<String, JsValue> {
    let choice = PUZZLES
        .iter()
        .copied()
        .find(|puzzle| puzzle.key == puzzle_key)
        .ok_or_else(|| JsValue::from_str("未対応のパズル形式です。"))?;
    const MAX_JSON_STRING_BYTES: usize =
        MAX_SCRAMBLE_BATCH_SIZE * (4_096 * 12 + 2) + (MAX_SCRAMBLE_BATCH_SIZE - 1) + 2;
    if scrambles_json.len() > MAX_JSON_STRING_BYTES {
        return Err(JsValue::from_str("スクランブル一覧のJSONが大きすぎます。"));
    }

    let mut deserializer = serde_json::Deserializer::from_str(scrambles_json);
    let ScrambleBatch(scrambles) =
        ScrambleBatch::deserialize(&mut deserializer).map_err(|error| {
            JsValue::from_str(&format!("スクランブル一覧のJSONが正しくありません: {error}"))
        })?;
    deserializer.end().map_err(|error| {
        JsValue::from_str(&format!("スクランブル一覧のJSONが正しくありません: {error}"))
    })?;
    let validations =
        scramble::validate_many(choice, &scrambles).map_err(|error| JsValue::from_str(&error))?;
    let results = validations
        .into_iter()
        .map(|result| ApiScrambleValidation { valid: result.valid, error: result.error })
        .collect::<Vec<_>>();
    serde_json::to_string(&results)
        .map_err(|error| JsValue::from_str(&format!("JSON変換に失敗しました: {error}")))
}

#[wasm_bindgen]
pub fn sora_supported_puzzles_json() -> Result<String, JsValue> {
    let puzzles: Vec<serde_json::Value> = PUZZLES
        .iter()
        .map(|puzzle| {
            serde_json::json!({
                "key": puzzle.key,
                "label": puzzle.label,
                "family": puzzle.family
            })
        })
        .collect();
    serde_json::to_string(&puzzles)
        .map_err(|error| JsValue::from_str(&format!("JSON変換に失敗しました: {error}")))
}

pub fn install_global_api() {
    let Some(window) = web_sys::window() else {
        return;
    };
    GLOBAL_API_CLOSURES.with(|stored| {
        if stored.borrow().is_some() {
            return;
        }

        let generate =
            Closure::wrap(Box::new(|puzzle_key: String, count: u32| -> Result<JsValue, JsValue> {
                log_api_result("generateScrambles", (|| { let json = sora_generate_scrambles(&puzzle_key, count)?; JSON::parse(&json) })())
            })
                as Box<dyn FnMut(String, u32) -> Result<JsValue, JsValue>>);

        let draw = Closure::wrap(Box::new(
            |puzzle_key: String, scramble_text: String| -> Result<String, JsValue> {
                log_api_result("drawScrambleSvg", sora_draw_scramble_svg(&puzzle_key, &scramble_text))
            },
        )
            as Box<dyn FnMut(String, String) -> Result<String, JsValue>>);

        let validate = Closure::wrap(Box::new(
            |puzzle_key: String, scramble_text: String| -> Result<bool, JsValue> {
                log_api_result("validateScramble", sora_validate_scramble(&puzzle_key, &scramble_text))
            },
        )
            as Box<dyn FnMut(String, String) -> Result<bool, JsValue>>);

        let generate_seeded = Closure::wrap(Box::new(
            |puzzle_key: String, seed: String, count: u32| -> Result<JsValue, JsValue> {
                log_api_result("generateSeededScrambles", (|| { let json = sora_generate_seeded_scrambles(&puzzle_key, &seed, count)?; JSON::parse(&json) })())
            },
        )
            as Box<dyn FnMut(String, String, u32) -> Result<JsValue, JsValue>>);

        let generate_async = Closure::wrap(Box::new(
            |puzzle_key: String, count: u32| -> Result<js_sys::Promise, JsValue> {
                let choice = PUZZLES
                    .iter()
                    .copied()
                    .find(|puzzle| puzzle.key == puzzle_key)
                    .ok_or_else(|| JsValue::from_str("未対応のパズル形式です。"))?;
                Ok(wasm_bindgen_futures::future_to_promise(async move {
                    let scrambles =
                        crate::scramble_worker::generate_many(choice, count as usize, None)
                            .await
                            .map_err(|error| {
                                let error = JsValue::from_str(&error);
                                web_sys::console::error_2(
                                    &JsValue::from_str("[sora API] generateScramblesAsync failed:"),
                                    &error,
                                );
                                error
                            })?;
                    let values = js_sys::Array::new();
                    for scramble in scrambles {
                        values.push(&JsValue::from_str(&scramble));
                    }
                    Ok(values.into())
                }))
            },
        )
            as Box<dyn FnMut(String, u32) -> Result<js_sys::Promise, JsValue>>);

        let generate_seeded_async = Closure::wrap(Box::new(
            |puzzle_key: String, seed: String, count: u32| -> Result<js_sys::Promise, JsValue> {
                let choice = PUZZLES
                    .iter()
                    .copied()
                    .find(|puzzle| puzzle.key == puzzle_key)
                    .ok_or_else(|| JsValue::from_str("未対応のパズル形式です。"))?;
                Ok(wasm_bindgen_futures::future_to_promise(async move {
                    let scrambles =
                        crate::scramble_worker::generate_many(choice, count as usize, Some(&seed))
                            .await
                            .map_err(|error| {
                                let error = JsValue::from_str(&error);
                                web_sys::console::error_2(
                                    &JsValue::from_str("[sora API] generateSeededScramblesAsync failed:"),
                                    &error,
                                );
                                error
                            })?;
                    let values = js_sys::Array::new();
                    for scramble in scrambles {
                        values.push(&JsValue::from_str(&scramble));
                    }
                    Ok(values.into())
                }))
            },
        )
            as Box<dyn FnMut(String, String, u32) -> Result<js_sys::Promise, JsValue>>);

        let validate_many = Closure::wrap(Box::new(
            |puzzle_key: String, scrambles: js_sys::Array| -> Result<JsValue, JsValue> {
                let count = scrambles.length() as usize;
                if !(1..=MAX_SCRAMBLE_BATCH_SIZE).contains(&count) {
                    return Err(JsValue::from_str(&format!(
                        "検証数は1〜{}の範囲で指定してください。",
                        MAX_SCRAMBLE_BATCH_SIZE
                    )));
                }

                let mut values = Vec::with_capacity(count);
                for index in 0..scrambles.length() {
                    let value = scrambles.get(index).as_string().ok_or_else(|| {
                        JsValue::from_str("スクランブル一覧は文字列の配列で指定してください。")
                    })?;
                    if value.chars().count() > 4_096 {
                        return Err(JsValue::from_str(
                            "スクランブルは4,096文字以内で入力してください。",
                        ));
                    }
                    values.push(value);
                }
                let json = serde_json::to_string(&values).map_err(|error| {
                    JsValue::from_str(&format!("JSON変換に失敗しました: {error}"))
                })?;
                log_api_result("validateScrambles", (|| { let result_json = sora_validate_scrambles(&puzzle_key, &json)?; JSON::parse(&result_json) })())
            },
        )
            as Box<dyn FnMut(String, js_sys::Array) -> Result<JsValue, JsValue>>);

        let supported_json = match sora_supported_puzzles_json() {
            Ok(json) => json,
            Err(error) => {
                web_sys::console::error_1(&error);
                return;
            }
        };
        let supported_puzzles = match JSON::parse(&supported_json) {
            Ok(value) => value,
            Err(error) => {
                web_sys::console::error_1(&error);
                return;
            }
        };
        let api = Object::new();
        let generate_set =
            Reflect::set(&api, &JsValue::from_str("generateScrambles"), generate.as_ref());
        let draw_set = Reflect::set(&api, &JsValue::from_str("drawScrambleSvg"), draw.as_ref());
        let validate_set =
            Reflect::set(&api, &JsValue::from_str("validateScramble"), validate.as_ref());
        let validate_many_set =
            Reflect::set(&api, &JsValue::from_str("validateScrambles"), validate_many.as_ref());
        let seeded_set = Reflect::set(
            &api,
            &JsValue::from_str("generateSeededScrambles"),
            generate_seeded.as_ref(),
        );
        let generate_async_set = Reflect::set(
            &api,
            &JsValue::from_str("generateScramblesAsync"),
            generate_async.as_ref(),
        );
        let seeded_async_set = Reflect::set(
            &api,
            &JsValue::from_str("generateSeededScramblesAsync"),
            generate_seeded_async.as_ref(),
        );
        let puzzles_set =
            Reflect::set(&api, &JsValue::from_str("supportedPuzzles"), &supported_puzzles);
        let version_set =
            Reflect::set(&api, &JsValue::from_str("apiVersion"), &JsValue::from_str("1"));
        if generate_set.is_ok()
            && draw_set.is_ok()
            && validate_set.is_ok()
            && validate_many_set.is_ok()
            && seeded_set.is_ok()
            && generate_async_set.is_ok()
            && seeded_async_set.is_ok()
            && puzzles_set.is_ok()
            && version_set.is_ok()
            && Reflect::set(&window, &JsValue::from_str("sora"), &api).is_ok()
        {
            *stored.borrow_mut() = Some(GlobalApiClosures {
                _generate: generate,
                _generate_seeded: generate_seeded,
                _generate_async: generate_async,
                _generate_seeded_async: generate_seeded_async,
                _draw: draw,
                _validate: validate,
                _validate_many: validate_many,
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_batch(json: &str) -> Result<ScrambleBatch, String> {
        let mut deserializer = serde_json::Deserializer::from_str(json);
        let batch =
            ScrambleBatch::deserialize(&mut deserializer).map_err(|error| error.to_string())?;
        deserializer.end().map_err(|error| error.to_string())?;
        Ok(batch)
    }

    #[test]
    fn bounded_batch_deserializer_accepts_the_maximum_size() {
        let json = serde_json::to_string(&vec!["R U"; MAX_SCRAMBLE_BATCH_SIZE])
            .expect("serialize test batch");
        let batch = parse_batch(&json).expect("maximum batch should be accepted");
        assert_eq!(batch.0.len(), MAX_SCRAMBLE_BATCH_SIZE);
    }

    #[test]
    fn bounded_batch_deserializer_rejects_empty_and_oversized_batches() {
        assert!(parse_batch("[]").is_err());

        let json = serde_json::to_string(&vec!["R U"; MAX_SCRAMBLE_BATCH_SIZE + 1])
            .expect("serialize oversized test batch");
        assert!(parse_batch(&json).is_err());
    }

    #[test]
    fn bounded_batch_deserializer_rejects_oversized_scramble_strings() {
        let oversized = "R".repeat(4_097);
        let json = serde_json::to_string(&vec![oversized]).expect("serialize oversized scramble");
        assert!(parse_batch(&json).is_err());
    }

    #[test]
    fn bounded_batch_deserializer_rejects_trailing_json() {
        assert!(parse_batch(r#"["R U"] false"#).is_err());
    }
}
