use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Penalty {
    #[default]
    None,
    PlusTwo,
    Dnf,
}

impl Penalty {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "",
            Self::PlusTwo => "+2",
            Self::Dnf => "DNF",
        }
    }
}

fn default_puzzle_key() -> String {
    "333".to_string()
}

fn default_session_id() -> String {
    "default".to_string()
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Solve {
    pub id: u64,
    pub time_ms: u64,
    pub scramble: String,
    #[serde(default = "default_puzzle_key")]
    pub puzzle_key: String,
    #[serde(default = "default_session_id")]
    pub session_id: String,
    #[serde(default)]
    pub comment: String,
    pub penalty: Penalty,
    pub timestamp_ms: u64,
    #[serde(default)]
    pub split_times_ms: Vec<u64>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Session {
    pub id: String,
    pub name: String,
    pub created_at_ms: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct SavedScramble {
    pub id: String,
    pub name: String,
    pub puzzle_key: String,
    pub algorithm: String,
    pub created_at_ms: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct SavedAlgorithm {
    pub id: String,
    pub name: String,
    pub category: String,
    pub puzzle_key: String,
    pub algorithm: String,
    #[serde(default)]
    pub notes: String,
    pub created_at_ms: u64,
    #[serde(default)]
    pub last_practiced_at_ms: Option<u64>,
    #[serde(default)]
    pub due_at_ms: u64,
    #[serde(default)]
    pub repetitions: u32,
    #[serde(default)]
    pub interval_days: u32,
    #[serde(default)]
    pub review_count: u32,
    #[serde(default)]
    pub again_count: u32,
    #[serde(default)]
    pub hard_count: u32,
    #[serde(default)]
    pub good_count: u32,
    #[serde(default)]
    pub easy_count: u32,
    #[serde(default)]
    pub practice_attempts: u32,
    #[serde(default)]
    pub practice_total_time_ms: u64,
    #[serde(default)]
    pub practice_best_time_ms: Option<u64>,
    #[serde(default)]
    pub practice_last_time_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct RgbColor { pub r: u8, pub g: u8, pub b: u8 }

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct BackupPalette {
    pub background: RgbColor, pub surface: RgbColor, pub text: RgbColor,
    pub muted: RgbColor, pub accent: RgbColor, pub border: RgbColor,
    pub timer: RgbColor, pub scramble: RgbColor, pub timer_surface: RgbColor,
    pub button: RgbColor, pub button_text: RgbColor, pub selection: RgbColor,
    pub success: RgbColor, pub warning: RgbColor, pub danger: RgbColor,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct BackupPreferences {
    pub palette: BackupPalette,
    pub inspection_enabled: bool,
    pub inspection_vibration_enabled: bool,
    pub metronome_vibration_enabled: bool,
    pub metronome_bpm: u16,
    pub compact_mode: bool,
    pub show_scramble_diagram: bool,
    pub image_orientation: String,
    pub target_single_ms: Option<u64>,
    pub target_ao5_ms: Option<u64>,
    pub daily_solve_goal: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct BackupDocument {
    pub version: u8,
    pub solves: Vec<Solve>,
    pub sessions: Vec<Session>,
    pub active_session_id: String,
    #[serde(default = "default_puzzle_key")]
    pub active_puzzle_key: String,
    #[serde(default)]
    pub saved_scrambles: Vec<SavedScramble>,
    #[serde(default)]
    pub saved_algorithms: Vec<SavedAlgorithm>,
    #[serde(default)]
    pub preferences: Option<BackupPreferences>,
}

/// Maximum number of phases supported by the timer.
pub const MAX_SOLVE_PHASES: usize = 20;

/// Produces a solve identifier that does not collide with retained solve history.
pub fn next_solve_id(solves: &[Solve], timestamp_ms: u64) -> u64 {
    let existing_ids = solves
        .iter()
        .map(|solve| solve.id)
        .collect::<std::collections::HashSet<_>>();
    let candidate = timestamp_ms
        .saturating_mul(1_000)
        .saturating_add(solves.len() as u64);

    if !existing_ids.contains(&candidate) {
        return candidate;
    }

    let mut next_candidate = candidate;
    loop {
        next_candidate = next_candidate.checked_add(1).unwrap_or(0);
        if !existing_ids.contains(&next_candidate) {
            return next_candidate;
        }
    }
}

/// Returns whether every solve has a distinct identifier.
pub fn has_unique_solve_ids(solves: &[Solve]) -> bool {
    let mut identifiers = std::collections::HashSet::with_capacity(solves.len());
    solves.iter().all(|solve| identifiers.insert(solve.id))
}

/// Rejects zero-duration solves unless they are recorded as DNF.
pub fn has_valid_solve_times(solves: &[Solve]) -> bool {
    solves.iter().all(|solve| {
        solve.time_ms > 0 || solve.penalty == Penalty::Dnf
    })
}

/// Checks that split times are increasing, within the solve, and within timer limits.
pub fn has_valid_solve_splits(solves: &[Solve]) -> bool {
    solves.iter().all(|solve| {
        if solve.split_times_ms.len() >= MAX_SOLVE_PHASES {
            return false;
        }

        let mut previous_split_ms = 0;
        solve.split_times_ms.iter().all(|&split_ms| {
            let is_valid = split_ms > previous_split_ms && split_ms < solve.time_ms;
            previous_split_ms = split_ms;
            is_valid
        })
    })
}

impl Solve {
    pub fn effective_time_ms(&self) -> Option<u64> {
        match self.penalty {
            Penalty::None => Some(self.time_ms),
            Penalty::PlusTwo => Some(self.time_ms.saturating_add(2_000)),
            Penalty::Dnf => None,
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn sample_solve(id: u64) -> Solve {
        Solve {
            id,
            time_ms: 12_340,
            scramble: "R U R'".to_string(),
            puzzle_key: "333".to_string(),
            session_id: "default".to_string(),
            comment: String::new(),
            penalty: Penalty::None,
            timestamp_ms: 1,
            split_times_ms: Vec::new(),
        }
    }

    #[test]
    fn next_solve_id_avoids_collisions_in_retained_history() {
        let timestamp_ms = 42;
        let mut solves = (0..2_000)
            .map(|index| sample_solve(index as u64))
            .collect::<Vec<_>>();
        let expected_collision = timestamp_ms * 1_000 + solves.len() as u64;
        solves[1_999].id = expected_collision;

        assert_eq!(next_solve_id(&solves, timestamp_ms), timestamp_ms * 1_000 + 2_001);
    }

    #[test]
    fn next_solve_id_handles_identifier_overflow() {
        let solves = vec![sample_solve(u64::MAX)];
        assert_eq!(next_solve_id(&solves, u64::MAX), 0);
    }

    #[test]
    fn solve_identifiers_must_be_unique() {
        assert!(has_unique_solve_ids(&[]));
        assert!(has_unique_solve_ids(&[sample_solve(1), sample_solve(2)]));
        assert!(!has_unique_solve_ids(&[sample_solve(1), sample_solve(1)]));
    }

    #[test]
    fn zero_duration_is_only_valid_for_dnf() {
        let normal = sample_solve(1);
        assert!(has_valid_solve_times(&[normal.clone()]));

        let mut zero_normal = normal.clone();
        zero_normal.time_ms = 0;
        assert!(!has_valid_solve_times(&[zero_normal]));

        let mut zero_dnf = normal;
        zero_dnf.time_ms = 0;
        zero_dnf.penalty = Penalty::Dnf;
        assert!(has_valid_solve_times(&[zero_dnf]));
    }

    #[test]
    fn split_times_must_be_ordered_and_inside_the_solve() {
        let mut solve = sample_solve(1);
        solve.time_ms = 10_000;
        solve.split_times_ms = vec![3_000, 7_000];
        assert!(has_valid_solve_splits(&[solve.clone()]));

        solve.split_times_ms = vec![7_000, 3_000];
        assert!(!has_valid_solve_splits(&[solve.clone()]));

        solve.split_times_ms = vec![3_000, 10_000];
        assert!(!has_valid_solve_splits(&[solve]));
    }

    #[test]
    fn split_times_cannot_exceed_the_supported_phase_count() {
        let mut solve = sample_solve(1);
        solve.time_ms = 25_000;
        solve.split_times_ms = (1..MAX_SOLVE_PHASES)
            .map(|phase| phase as u64 * 1_000)
            .collect();
        assert!(has_valid_solve_splits(&[solve.clone()]));

        solve.split_times_ms.push(20_000);
        assert!(!has_valid_solve_splits(&[solve]));
    }

    #[test]
    fn legacy_solve_json_defaults_to_main_three_by_three_session() {
        let json = r#"{
            "id": 42,
            "time_ms": 12340,
            "scramble": "R U R'",
            "penalty": "none",
            "timestamp_ms": 1700000000000
        }"#;
        let solve: Solve = serde_json::from_str(json).expect("legacy solve should deserialize");
        assert_eq!(solve.puzzle_key, "333");
        assert_eq!(solve.session_id, "default");
        assert!(solve.split_times_ms.is_empty());
    }

    #[test]
    fn previous_version_one_backup_defaults_to_three_by_three() {
        let json = r#"{
            "version": 1,
            "solves": [],
            "sessions": [{"id":"default","name":"メイン","created_at_ms":0}],
            "active_session_id": "default"
        }"#;
        let backup: BackupDocument = serde_json::from_str(json).expect("old v1 backup should deserialize");
        assert_eq!(backup.active_puzzle_key, "333");
        assert!(backup.saved_scrambles.is_empty());
        assert!(backup.saved_algorithms.is_empty());
    }

    #[test]
    fn versioned_backup_keeps_session_metadata() {
        let backup = BackupDocument {
            version: 1,
            solves: vec![Solve {
                id: 7,
                time_ms: 8_420,
                scramble: "R U".to_string(),
                puzzle_key: "333".to_string(),
                session_id: "practice".to_string(),
                comment: "初回テスト".to_string(),
                penalty: Penalty::None,
                timestamp_ms: 100,
                split_times_ms: vec![4_000, 8_000],
            }],
            sessions: vec![Session {
                id: "practice".to_string(),
                name: "朝練".to_string(),
                created_at_ms: 50,
            }],
            active_session_id: "practice".to_string(),
            active_puzzle_key: "333".to_string(),
            saved_scrambles: vec![SavedScramble {
                id: "saved-1".to_string(),
                name: "練習用".to_string(),
                puzzle_key: "333".to_string(),
                algorithm: "R U R'".to_string(),
                created_at_ms: 75,
            }],
            saved_algorithms: vec![SavedAlgorithm {
                id: "algorithm-1".to_string(),
                name: "Sune".to_string(),
                category: "OLL".to_string(),
                puzzle_key: "333".to_string(),
                algorithm: "R U R' U R U2 R'".to_string(),
                notes: "右前にケースを置く".to_string(),
                created_at_ms: 80,
                last_practiced_at_ms: None,
                due_at_ms: 80,
                repetitions: 0,
                interval_days: 0,
                review_count: 0,
                again_count: 0,
                hard_count: 0,
                good_count: 0,
                easy_count: 0,
                practice_attempts: 0,
                practice_total_time_ms: 0,
                practice_best_time_ms: None,
                practice_last_time_ms: None,
            }],
            preferences: None,
        };
        let json = serde_json::to_string(&backup).expect("backup should serialize");
        let restored: BackupDocument = serde_json::from_str(&json).expect("backup should deserialize");
        assert_eq!(restored, backup);
    }
}
