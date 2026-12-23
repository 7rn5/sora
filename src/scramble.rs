use tnoodle::{java::JavaRandom, PuzzleRegistry};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PuzzleChoice {
    pub key: &'static str,
    pub label: &'static str,
    pub family: &'static str,
}

pub const PUZZLES: [PuzzleChoice; 14] = [
    PuzzleChoice { key: "222", label: "2×2", family: "Cube" },
    PuzzleChoice { key: "333", label: "3×3", family: "Cube" },
    PuzzleChoice { key: "444", label: "4×4", family: "Cube" },
    PuzzleChoice { key: "555", label: "5×5", family: "Cube" },
    PuzzleChoice { key: "666", label: "6×6", family: "Cube" },
    PuzzleChoice { key: "777", label: "7×7", family: "Cube" },
    PuzzleChoice { key: "pyram", label: "Pyraminx", family: "Other" },
    PuzzleChoice { key: "skewb", label: "Skewb", family: "Other" },
    PuzzleChoice { key: "minx", label: "Megaminx", family: "Other" },
    PuzzleChoice { key: "clock", label: "Clock", family: "Other" },
    PuzzleChoice { key: "sq1", label: "Square-1", family: "Other" },
    PuzzleChoice { key: "fto", label: "FTO", family: "Other" },
    PuzzleChoice { key: "333ni", label: "3×3 BLD", family: "Blind" },
    PuzzleChoice { key: "333fm", label: "3×3 FMC", family: "Other" },
];

pub fn generate(choice: PuzzleChoice) -> Result<String, String> {
    let puzzle = PuzzleRegistry::from_key(choice.key)
        .ok_or_else(|| format!("Unknown puzzle key: {}", choice.key))?;
    let mut random = JavaRandom::new(secure_seed()?);
    Ok(puzzle.scrambler().generate_wca_scramble(&mut random))
}

pub fn generate_many(choice: PuzzleChoice, count: usize) -> Result<Vec<String>, String> {
    if !(1..=50).contains(&count) {
        return Err("生成数は1〜50の範囲で指定してください。".to_string());
    }

    (0..count).map(|_| generate(choice)).collect()
}

#[cfg(target_arch = "wasm32")]
fn secure_seed() -> Result<i64, String> {
    let window = web_sys::window().ok_or_else(|| "ブラウザーのウィンドウを取得できません。".to_string())?;
    let crypto = window.crypto().map_err(|error| format!("安全な乱数源を取得できません: {error:?}"))?;
    let mut bytes = [0_u8; 8];
    crypto.get_random_values_with_u8_array(&mut bytes)
        .map_err(|error| format!("乱数生成に失敗しました: {error:?}"))?;
    Ok(i64::from_le_bytes(bytes))
}

#[cfg(not(target_arch = "wasm32"))]
fn secure_seed() -> Result<i64, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos() as u64;
    Ok((time ^ COUNTER.fetch_add(1, Ordering::Relaxed)) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_common_wca_puzzles() {
        assert!(PUZZLES.iter().any(|puzzle| puzzle.key == "333"));
        assert!(PUZZLES.iter().any(|puzzle| puzzle.key == "pyram"));
        assert!(PUZZLES.iter().any(|puzzle| puzzle.key == "sq1"));
    }

    #[test]
    fn generates_a_three_by_three_scramble() {
        let choice = PUZZLES.iter().find(|puzzle| puzzle.key == "333").copied().unwrap();
        let scramble = generate(choice).expect("3x3 scramble should generate");
        assert!(!scramble.trim().is_empty());
        assert!(scramble.split_whitespace().count() >= 15);
    }

    #[test]
    fn generates_a_batch_with_the_requested_size() {
        let choice = PUZZLES.iter().find(|puzzle| puzzle.key == "333").copied().unwrap();
        let scrambles = generate_many(choice, 12).expect("batch generation should succeed");
        assert_eq!(scrambles.len(), 12);
        assert!(scrambles.iter().all(|scramble| !scramble.trim().is_empty()));
    }

    #[test]
    fn rejects_batch_sizes_outside_the_public_api_limit() {
        let choice = PUZZLES.iter().find(|puzzle| puzzle.key == "333").copied().unwrap();
        assert!(generate_many(choice, 0).is_err());
        assert!(generate_many(choice, 51).is_err());
    }
}
