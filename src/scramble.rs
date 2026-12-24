use std::time::Duration;
use tnoodle::{puzzle::CubePuzzle, Puzzle, PuzzleRegistry};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PuzzleChoice {
    pub key: &'static str,
    pub label: &'static str,
    pub family: &'static str,
}

/// Maximum number of scrambles accepted by batch operations.
pub const MAX_SCRAMBLE_BATCH_SIZE: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScrambleValidation {
    pub valid: bool,
    pub error: Option<String>,
}

pub const PUZZLES: [PuzzleChoice; 17] = [
    PuzzleChoice { key: "222", label: "2×2", family: "Cube" },
    PuzzleChoice { key: "333", label: "3×3", family: "Cube" },
    PuzzleChoice { key: "333oh", label: "3×3 OH", family: "Other" },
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
    PuzzleChoice { key: "444ni", label: "4×4 BLD", family: "Blind" },
    PuzzleChoice { key: "555ni", label: "5×5 BLD", family: "Blind" },
];

fn generate_from_official_puzzle(choice: PuzzleChoice, count: usize) -> Result<Vec<String>, String> {
    if !(1..=MAX_SCRAMBLE_BATCH_SIZE).contains(&count) {
        return Err(format!("生成数は1〜{}の範囲で指定してください。", MAX_SCRAMBLE_BATCH_SIZE));
    }

    let results = match choice.key {
        "333" | "333oh" => CubePuzzle::three_by_three()
            .with_min_search_time(Duration::from_millis(200))
            .generate_scrambles(count),
        "333ni" => CubePuzzle::three_by_three_no_inspection()
            .with_min_search_time(Duration::from_millis(200))
            .generate_scrambles(count),
        "333fm" => CubePuzzle::three_by_three_fewest_moves()
            .with_min_search_time(Duration::from_millis(200))
            .generate_scrambles(count),
        _ => {
            let registry = PuzzleRegistry::from_key(choice.key)
                .ok_or_else(|| format!("Unknown puzzle key: {}", choice.key))?;
            registry.scrambler().generate_scrambles(count)
        }
    };

    if results.len() != count {
        return Err(format!(
            "要求数と生成数が一致しません（要求: {count}、生成: {}）。",
            results.len()
        ));
    }

    Ok(results)
}

pub fn generate(choice: PuzzleChoice) -> Result<String, String> {
    generate_many(choice, 1)?
        .into_iter()
        .next()
        .ok_or_else(|| "スクランブルを生成できませんでした。".to_string())
}

pub fn generate_many(choice: PuzzleChoice, count: usize) -> Result<Vec<String>, String> {
    generate_from_official_puzzle(choice, count)
}

pub fn generate_seeded_many(
    choice: PuzzleChoice,
    seed: &str,
    count: usize,
) -> Result<Vec<String>, String> {
    if !(1..=MAX_SCRAMBLE_BATCH_SIZE).contains(&count) {
        return Err(format!("生成数は1〜{}の範囲で指定してください。", MAX_SCRAMBLE_BATCH_SIZE));
    }
    let seed = seed.trim();
    if seed.is_empty() {
        return Err("シードを入力してください。".to_string());
    }
    if seed.chars().count() > 128 {
        return Err("シードは128文字以内で入力してください。".to_string());
    }

    let results = match choice.key {
        "333" | "333oh" => CubePuzzle::three_by_three()
            .with_min_search_time(Duration::from_millis(200))
            .generate_seeded_scrambles(seed, count),
        "333ni" => CubePuzzle::three_by_three_no_inspection()
            .with_min_search_time(Duration::from_millis(200))
            .generate_seeded_scrambles(seed, count),
        "333fm" => CubePuzzle::three_by_three_fewest_moves()
            .with_min_search_time(Duration::from_millis(200))
            .generate_seeded_scrambles(seed, count),
        _ => {
            let registry = PuzzleRegistry::from_key(choice.key)
                .ok_or_else(|| format!("Unknown puzzle key: {}", choice.key))?;
            registry.scrambler().generate_seeded_scrambles(seed, count)
        }
    };

    if results.len() != count {
        return Err(format!(
            "要求数と生成数が一致しません（要求: {count}、生成: {}）。",
            results.len()
        ));
    }

    Ok(results)
}


pub fn validate_scramble(choice: PuzzleChoice, scramble: &str) -> Result<(), String> {
    let normalized = scramble.trim();
    if normalized.is_empty() {
        return Err("スクランブルを入力してください。".to_string());
    }
    if normalized.chars().count() > 4_096 {
        return Err("スクランブルは4,096文字以内で入力してください。".to_string());
    }
    draw_svg(choice, normalized).map(|_| ())
}

/// Validates a batch independently so one invalid scramble does not hide other results.
pub fn validate_many(
    choice: PuzzleChoice,
    scrambles: &[String],
) -> Result<Vec<ScrambleValidation>, String> {
    if !(1..=MAX_SCRAMBLE_BATCH_SIZE).contains(&scrambles.len()) {
        return Err(format!(
            "検証数は1〜{}の範囲で指定してください。",
            MAX_SCRAMBLE_BATCH_SIZE
        ));
    }

    Ok(scrambles
        .iter()
        .enumerate()
        .map(|(index, scramble)| match validate_scramble(choice, scramble) {
            Ok(()) => ScrambleValidation {
                valid: true,
                error: None,
            },
            Err(error) => ScrambleValidation {
                valid: false,
                error: Some(format!("{}件目: {}", index + 1, error)),
            },
        })
        .collect())
}

pub fn draw_svg(choice: PuzzleChoice, scramble: &str) -> Result<String, String> {
    let drawing = match choice.key {
        "333" | "333oh" => CubePuzzle::three_by_three().draw_scramble(Some(scramble), None),
        "333ni" => CubePuzzle::three_by_three_no_inspection().draw_scramble(Some(scramble), None),
        "333fm" => CubePuzzle::three_by_three_fewest_moves().draw_scramble(Some(scramble), None),
        _ => {
            let registry = PuzzleRegistry::from_key(choice.key)
                .ok_or_else(|| format!("Unknown puzzle key: {}", choice.key))?;
            registry.scrambler().draw_scramble(Some(scramble), None)
        }
    };

    drawing
        .map(|svg| svg.to_string())
        .map_err(|error| format!("SVG描画に失敗しました: {error}"))
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_common_wca_puzzles() {
        assert!(PUZZLES.iter().any(|puzzle| puzzle.key == "333"));
        assert!(PUZZLES.iter().any(|puzzle| puzzle.key == "333oh"));
        assert!(PUZZLES.iter().any(|puzzle| puzzle.key == "pyram"));
        assert!(PUZZLES.iter().any(|puzzle| puzzle.key == "sq1"));
        assert!(PUZZLES.iter().any(|puzzle| puzzle.key == "444ni"));
        assert!(PUZZLES.iter().any(|puzzle| puzzle.key == "555ni"));
    }

    #[test]
    fn generates_a_three_by_three_scramble() {
        let choice = PUZZLES.iter().find(|puzzle| puzzle.key == "333").copied().unwrap();
        let scramble = generate(choice).expect("3x3 scramble should generate");
        assert!(!scramble.trim().is_empty());
        assert!(scramble.split_whitespace().count() >= 15);
    }

    #[test]
    fn seeded_two_by_two_generation_is_repeatable() {
        let choice = PUZZLES.iter().find(|puzzle| puzzle.key == "222").copied().unwrap();
        let first = generate_seeded_many(choice, "sora-repeatability-test", 5)
            .expect("seeded generation should succeed");
        let second = generate_seeded_many(choice, "sora-repeatability-test", 5)
            .expect("same seed should generate again");
        assert_eq!(first, second);
        assert_eq!(first.len(), 5);
    }

    #[test]
    fn seeded_three_by_three_generation_returns_requested_batch() {
        let choice = PUZZLES.iter().find(|puzzle| puzzle.key == "333").copied().unwrap();
        let generated = generate_seeded_many(choice, "sora-3x3-seed", 5)
            .expect("seeded 3x3 generation should succeed");
        assert_eq!(generated.len(), 5);
        assert!(generated.iter().all(|scramble| !scramble.trim().is_empty()));
    }

    #[test]
    fn seeded_generation_validates_seed_and_batch_size() {
        let choice = PUZZLES.iter().find(|puzzle| puzzle.key == "333").copied().unwrap();
        assert!(generate_seeded_many(choice, "", 1).is_err());
        assert!(generate_seeded_many(choice, "x".repeat(129).as_str(), 1).is_err());
        assert!(generate_seeded_many(choice, "seed", 0).is_err());
        assert!(generate_seeded_many(choice, "seed", 51).is_err());
    }

    #[test]
    fn draws_a_three_by_three_scramble_as_svg() {
        let choice = PUZZLES.iter().find(|puzzle| puzzle.key == "333").copied().unwrap();
        let svg = draw_svg(choice, "R U R'").expect("scramble drawing should succeed");
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("</svg>"));
    }

    #[test]
    fn validates_and_rejects_custom_three_by_three_scrambles() {
        let choice = PUZZLES.iter().find(|puzzle| puzzle.key == "333").copied().unwrap();
        assert!(validate_scramble(choice, "R U R'").is_ok());
        assert!(validate_scramble(choice, "").is_err());
        assert!(validate_scramble(choice, "R X R").is_err());
        assert!(validate_scramble(choice, "R ".repeat(2_050).as_str()).is_err());
    }

    #[test]
    fn validates_batches_independently_and_preserves_item_order() {
        let choice = PUZZLES.iter().find(|puzzle| puzzle.key == "333").copied().unwrap();
        let scrambles = vec![
            "R U R'".to_string(),
            "R X R".to_string(),
            String::new(),
            "F2 U2".to_string(),
        ];

        let results = validate_many(choice, &scrambles).expect("batch validation should succeed");
        assert_eq!(results.len(), 4);
        assert!(results[0].valid);
        assert_eq!(results[0].error, None);
        assert!(!results[1].valid);
        assert!(results[1].error.as_deref().is_some_and(|error| error.starts_with("2件目:")));
        assert!(!results[2].valid);
        assert!(results[2].error.as_deref().is_some_and(|error| error.starts_with("3件目:")));
        assert!(results[3].valid);
    }

    #[test]
    fn batch_validation_rejects_empty_and_oversized_requests() {
        let choice = PUZZLES.iter().find(|puzzle| puzzle.key == "333").copied().unwrap();
        assert!(validate_many(choice, &[]).is_err());

        let scrambles = vec!["R U".to_string(); MAX_SCRAMBLE_BATCH_SIZE + 1];
        assert!(validate_many(choice, &scrambles).is_err());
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
