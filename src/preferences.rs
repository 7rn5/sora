use crate::models::{
    BackupPalette, BackupPreferences, RgbColor, SavedAlgorithm, SavedScramble, Session,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct TimerElementPosition {
    pub x: u8,
    pub y: u8,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct TimerLayout {
    pub positions: BTreeMap<String, TimerElementPosition>,
}

impl Default for TimerLayout {
    fn default() -> Self {
        let positions = [
            ("scramble", 50, 10), ("stats", 12, 40), ("status", 50, 27),
            ("timer", 50, 49), ("penalty", 50, 66), ("diagram", 12, 86),
            ("metronome", 88, 86), ("splits", 50, 78), ("controls", 50, 93),
        ].into_iter().map(|(key, x, y)| (key.to_string(), TimerElementPosition { x, y })).collect();
        Self { positions }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub background_color: String,
    pub surface_color: String,
    pub text_color: String,
    pub muted_color: String,
    pub accent_color: String,
    pub border_color: String,
    pub timer_color: String,
    pub scramble_color: String,
    pub timer_surface_color: String,
    pub button_color: String,
    pub button_text_color: String,
    pub selection_color: String,
    pub success_color: String,
    pub warning_color: String,
    pub danger_color: String,
    pub inspection_enabled: bool,
    pub inspection_vibration_enabled: bool,
    pub metronome_vibration_enabled: bool,
    pub metronome_bpm: u16,
    pub compact_mode: bool,
    pub show_milliseconds: bool,
    pub scramble_click_action: String,
    pub show_scramble_diagram: bool,
    pub timer_background: Option<String>,
    pub image_orientation: String,
    pub sessions: Vec<Session>,
    pub saved_scrambles: Vec<SavedScramble>,
    pub saved_algorithms: Vec<SavedAlgorithm>,
    pub active_session_id: String,
    pub active_puzzle_key: String,
    pub target_single_ms: Option<u64>,
    pub target_ao5_ms: Option<u64>,
    pub daily_solve_goal: u32,
    pub ui_font: String,
    pub timer_font: String,
    pub heading_font: String,
    #[serde(alias = "scramble_font_scale")]
    pub scramble_font_size_px: u16,
    pub timer_layout: TimerLayout,
}

impl Preferences {
    fn rgb_color(value: &str, fallback: &str) -> RgbColor {
        let value = value.strip_prefix('#').unwrap_or(value);
        let fallback = fallback.strip_prefix('#').unwrap_or(fallback);
        let parsed = |raw: &str| -> Option<RgbColor> {
            if raw.len() != 6 || !raw.is_ascii() {
                return None;
            }
            Some(RgbColor {
                r: u8::from_str_radix(&raw[0..2], 16).ok()?,
                g: u8::from_str_radix(&raw[2..4], 16).ok()?,
                b: u8::from_str_radix(&raw[4..6], 16).ok()?,
            })
        };
        parsed(value).or_else(|| parsed(fallback)).unwrap_or(RgbColor { r: 0, g: 0, b: 0 })
    }

    fn rgb_hex(color: RgbColor) -> String {
        format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
    }

    /// Creates a portable settings snapshot. Background images are intentionally excluded.
    pub fn to_backup_preferences(&self) -> BackupPreferences {
        let defaults = Self::default();
        BackupPreferences {
            palette: BackupPalette {
                background: Self::rgb_color(&self.background_color, &defaults.background_color),
                surface: Self::rgb_color(&self.surface_color, &defaults.surface_color),
                text: Self::rgb_color(&self.text_color, &defaults.text_color),
                muted: Self::rgb_color(&self.muted_color, &defaults.muted_color),
                accent: Self::rgb_color(&self.accent_color, &defaults.accent_color),
                border: Self::rgb_color(&self.border_color, &defaults.border_color),
                timer: Self::rgb_color(&self.timer_color, &defaults.timer_color),
                scramble: Self::rgb_color(&self.scramble_color, &defaults.scramble_color),
                timer_surface: Self::rgb_color(
                    &self.timer_surface_color,
                    &defaults.timer_surface_color,
                ),
                button: Self::rgb_color(&self.button_color, &defaults.button_color),
                button_text: Self::rgb_color(&self.button_text_color, &defaults.button_text_color),
                selection: Self::rgb_color(&self.selection_color, &defaults.selection_color),
                success: Self::rgb_color(&self.success_color, &defaults.success_color),
                warning: Self::rgb_color(&self.warning_color, &defaults.warning_color),
                danger: Self::rgb_color(&self.danger_color, &defaults.danger_color),
            },
            inspection_enabled: self.inspection_enabled,
            inspection_vibration_enabled: self.inspection_vibration_enabled,
            metronome_vibration_enabled: self.metronome_vibration_enabled,
            metronome_bpm: self.metronome_bpm.clamp(30, 240),
            compact_mode: self.compact_mode,
            show_scramble_diagram: self.show_scramble_diagram,
            image_orientation: self.image_orientation.clone(),
            target_single_ms: self.target_single_ms,
            target_ao5_ms: self.target_ao5_ms,
            daily_solve_goal: self.daily_solve_goal,
        }
    }

    /// Restores portable settings while preserving the current browser-only background image.
    pub fn apply_backup_preferences(&mut self, backup: BackupPreferences) {
        let palette = backup.palette;
        self.background_color = Self::rgb_hex(palette.background);
        self.surface_color = Self::rgb_hex(palette.surface);
        self.text_color = Self::rgb_hex(palette.text);
        self.muted_color = Self::rgb_hex(palette.muted);
        self.accent_color = Self::rgb_hex(palette.accent);
        self.border_color = Self::rgb_hex(palette.border);
        self.timer_color = Self::rgb_hex(palette.timer);
        self.scramble_color = Self::rgb_hex(palette.scramble);
        self.timer_surface_color = Self::rgb_hex(palette.timer_surface);
        self.button_color = Self::rgb_hex(palette.button);
        self.button_text_color = Self::rgb_hex(palette.button_text);
        self.selection_color = Self::rgb_hex(palette.selection);
        self.success_color = Self::rgb_hex(palette.success);
        self.warning_color = Self::rgb_hex(palette.warning);
        self.danger_color = Self::rgb_hex(palette.danger);
        self.inspection_enabled = backup.inspection_enabled;
        self.inspection_vibration_enabled = backup.inspection_vibration_enabled;
        self.metronome_vibration_enabled = backup.metronome_vibration_enabled;
        self.metronome_bpm = backup.metronome_bpm.clamp(30, 240);
        self.compact_mode = backup.compact_mode;
        self.show_scramble_diagram = backup.show_scramble_diagram;
        self.image_orientation = if backup.image_orientation == "portrait" {
            "portrait".to_string()
        } else {
            "landscape".to_string()
        };
        self.target_single_ms = backup.target_single_ms;
        self.target_ao5_ms = backup.target_ao5_ms;
        self.daily_solve_goal = backup.daily_solve_goal.min(500);
    }

    /// Checks persisted settings before they are accepted during startup or migration.
    pub fn validate_for_storage(&self) -> Result<(), String> {
        let valid_font = |font: &str| matches!(font, "Google Sans" | "Roboto Mono" | "Oswald" | "Arial" | "Helvetica" | "Verdana" | "Tahoma" | "Trebuchet MS" | "Georgia" | "Times New Roman" | "Garamond" | "Palatino Linotype" | "Courier New" | "Consolas" | "Menlo" | "Monaco" | "SF Pro Display" | "Segoe UI" | "Calibri" | "Candara" | "Bahnschrift" | "Impact" | "Century Gothic" | "Yu Gothic" | "Meiryo" | "Hiragino Kaku Gothic ProN" | "Noto Sans JP" | "Noto Serif JP" | "BIZ UDPGothic" | "MS Gothic" | "MS Mincho");
        if !valid_font(&self.ui_font)
            || !valid_font(&self.timer_font)
            || !valid_font(&self.heading_font)
            || !(12..=200).contains(&self.scramble_font_size_px)
        {
            return Err("フォント設定が正しくありません".to_string());
        }

        if self.sessions.is_empty() || self.sessions.len() > 50 {
            return Err("セッション数が正しくありません".to_string());
        }

        let session_ids: std::collections::HashSet<&str> =
            self.sessions.iter().map(|session| session.id.as_str()).collect();
        if session_ids.len() != self.sessions.len()
            || self
                .sessions
                .iter()
                .any(|session| session.id.trim().is_empty() || session.name.trim().is_empty())
        {
            return Err("セッション情報が正しくありません".to_string());
        }
        if !session_ids.contains(self.active_session_id.as_str()) {
            return Err("選択中セッションが見つかりません".to_string());
        }
        if !crate::scramble::PUZZLES.iter().any(|puzzle| puzzle.key == self.active_puzzle_key) {
            return Err("選択中の種目が見つかりません".to_string());
        }

        if self.saved_scrambles.len() > 100 {
            return Err("保存スクランブルは100件まで保存できます".to_string());
        }
        let scramble_ids: std::collections::HashSet<&str> =
            self.saved_scrambles.iter().map(|saved| saved.id.as_str()).collect();
        if scramble_ids.len() != self.saved_scrambles.len() {
            return Err("保存スクランブルのIDが重複しています".to_string());
        }
        for saved in &self.saved_scrambles {
            if saved.id.trim().is_empty() || saved.name.trim().is_empty() {
                return Err("保存スクランブルの情報が正しくありません".to_string());
            }
            let choice = crate::scramble::PUZZLES
                .iter()
                .find(|puzzle| puzzle.key == saved.puzzle_key)
                .copied()
                .ok_or_else(|| "保存スクランブルに未対応の種目があります".to_string())?;
            crate::scramble::validate_scramble(choice, &saved.algorithm)
                .map_err(|_| "保存スクランブルの手順が正しくありません".to_string())?;
        }

        if self.saved_algorithms.len() > 500 {
            return Err("アルゴリズムは500件まで保存できます".to_string());
        }
        let algorithm_ids: std::collections::HashSet<&str> =
            self.saved_algorithms.iter().map(|algorithm| algorithm.id.as_str()).collect();
        if algorithm_ids.len() != self.saved_algorithms.len() {
            return Err("アルゴリズムIDが重複しています".to_string());
        }
        for algorithm in &self.saved_algorithms {
            if algorithm.id.trim().is_empty()
                || algorithm.name.trim().is_empty()
                || algorithm.name.chars().count() > 48
                || !matches!(
                    algorithm.category.as_str(),
                    "OLL" | "PLL" | "F2L" | "ZBLL" | "CLL" | "Other"
                )
                || algorithm.category.chars().count() > 16
                || algorithm.repetitions > algorithm.review_count
                || algorithm.notes.chars().count() > 500
                || algorithm.algorithm.trim().is_empty()
                || algorithm.algorithm.chars().count() > 256
                || (algorithm.review_count != u32::MAX
                    && u64::from(algorithm.again_count)
                        + u64::from(algorithm.hard_count)
                        + u64::from(algorithm.good_count)
                        + u64::from(algorithm.easy_count)
                        > u64::from(algorithm.review_count))
            {
                return Err("アルゴリズムライブラリのデータが正しくありません".to_string());
            }

            let choice = crate::scramble::PUZZLES
                .iter()
                .find(|puzzle| puzzle.key == algorithm.puzzle_key)
                .copied()
                .ok_or_else(|| "アルゴリズムに未対応の種目があります".to_string())?;
            crate::scramble::validate_scramble(choice, &algorithm.algorithm)
                .map_err(|_| "アルゴリズムの手順が正しくありません".to_string())?;
        }

        if !matches!(self.scramble_click_action.as_str(), "next" | "copy" | "previous") {
            return Err("スクランブルクリック時の動作が正しくありません".to_string());
        }

        Ok(())
    }

    /// Migrates only the untouched original light palette to the current black-and-white default.
    /// User-selected palettes and custom colors are preserved.
    pub fn migrate_legacy_light_palette(&mut self) -> bool {
        let defaults = Self::default();
        let is_legacy_default = self.background_color == "#ffffff"
            && self.surface_color == "#f4f4f4"
            && self.text_color == "#111111"
            && self.muted_color == "#666666"
            && self.accent_color == "#111111"
            && self.border_color == "#dedede"
            && self.timer_color == "#111111"
            && self.scramble_color == "#111111"
            && self.timer_surface_color == "#f4f4f4"
            && self.button_color == "#111111"
            && self.button_text_color == "#ffffff"
            && self.selection_color == "#e8e8e8"
            && self.success_color == "#111111"
            && self.warning_color == "#9a6700"
            && self.danger_color == "#c23a3a";
        let is_legacy_partial_background = self.background_color == "#ffffff"
            && self.surface_color == defaults.surface_color
            && self.text_color == defaults.text_color
            && self.muted_color == defaults.muted_color
            && self.accent_color == defaults.accent_color
            && self.border_color == defaults.border_color
            && self.timer_color == defaults.timer_color
            && self.scramble_color == defaults.scramble_color
            && self.timer_surface_color == defaults.timer_surface_color
            && self.button_color == defaults.button_color
            && self.button_text_color == defaults.button_text_color
            && self.selection_color == defaults.selection_color
            && self.success_color == defaults.success_color
            && self.warning_color == defaults.warning_color
            && self.danger_color == defaults.danger_color;

        if !is_legacy_default && !is_legacy_partial_background {
            return false;
        }
        self.background_color = defaults.background_color;
        self.surface_color = defaults.surface_color;
        self.text_color = defaults.text_color;
        self.muted_color = defaults.muted_color;
        self.accent_color = defaults.accent_color;
        self.border_color = defaults.border_color;
        self.timer_color = defaults.timer_color;
        self.scramble_color = defaults.scramble_color;
        self.timer_surface_color = defaults.timer_surface_color;
        self.button_color = defaults.button_color;
        self.button_text_color = defaults.button_text_color;
        self.selection_color = defaults.selection_color;
        self.success_color = defaults.success_color;
        self.warning_color = defaults.warning_color;
        self.danger_color = defaults.danger_color;
        true
    }
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            background_color: "#000000".to_string(),
            surface_color: "#111111".to_string(),
            text_color: "#ffffff".to_string(),
            muted_color: "#aaaaaa".to_string(),
            accent_color: "#ffffff".to_string(),
            border_color: "#333333".to_string(),
            timer_color: "#ffffff".to_string(),
            scramble_color: "#ffffff".to_string(),
            timer_surface_color: "#090909".to_string(),
            button_color: "#ffffff".to_string(),
            button_text_color: "#000000".to_string(),
            selection_color: "#292929".to_string(),
            success_color: "#77c99b".to_string(),
            warning_color: "#f1c76e".to_string(),
            danger_color: "#ff7777".to_string(),
            inspection_enabled: false,
            inspection_vibration_enabled: false,
            metronome_vibration_enabled: false,
            metronome_bpm: 100,
            compact_mode: false,
            show_milliseconds: false,
            scramble_click_action: "next".to_string(),
            show_scramble_diagram: false,
            timer_background: None,
            image_orientation: "landscape".to_string(),
            sessions: vec![Session {
                id: "default".to_string(),
                name: "メイン".to_string(),
                created_at_ms: 0,
            }],
            saved_scrambles: Vec::new(),
            saved_algorithms: Vec::new(),
            active_session_id: "default".to_string(),
            active_puzzle_key: "333".to_string(),
            target_single_ms: None,
            target_ao5_ms: None,
            daily_solve_goal: 0,
            ui_font: "Google Sans".to_string(),
            timer_font: "Roboto Mono".to_string(),
            heading_font: "Oswald".to_string(),
            scramble_font_size_px: 50,
            timer_layout: TimerLayout::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_preferences_serialize_palette_as_rgb_and_omit_background_images() {
        let mut preferences = Preferences::default();
        preferences.background_color = "#1234ab".to_string();
        preferences.timer_background = Some("data:image/png;base64,ignored".to_string());
        let backup = preferences.to_backup_preferences();
        let json = serde_json::to_string(&backup).expect("backup preferences should serialize");
        assert!(json.contains("\"background\":{\"r\":18,\"g\":52,\"b\":171}"));
        assert!(!json.contains("timer_background"));
        let mut restored = Preferences::default();
        restored.timer_background = Some("keep-local-image".to_string());
        restored.apply_backup_preferences(
            serde_json::from_str(&json).expect("backup preferences should deserialize"),
        );
        assert_eq!(restored.background_color, "#1234ab");
        assert_eq!(restored.timer_background.as_deref(), Some("keep-local-image"));
    }

    #[test]
    fn default_preferences_pass_storage_validation() {
        assert!(Preferences::default().validate_for_storage().is_ok());
    }

    #[test]
    fn storage_validation_rejects_invalid_session_references() {
        let mut preferences = Preferences::default();
        preferences.active_session_id = "missing".to_string();
        assert!(preferences.validate_for_storage().is_err());

        let mut preferences = Preferences::default();
        preferences.sessions.push(Session {
            id: "default".to_string(),
            name: "Duplicate".to_string(),
            created_at_ms: 1,
        });
        assert!(preferences.validate_for_storage().is_err());
    }

    #[test]
    fn storage_validation_rejects_invalid_saved_scrambles() {
        let mut preferences = Preferences::default();
        preferences.saved_scrambles.push(SavedScramble {
            id: "saved-1".to_string(),
            name: "Invalid".to_string(),
            puzzle_key: "unknown".to_string(),
            algorithm: "R U".to_string(),
            created_at_ms: 1,
        });
        assert!(preferences.validate_for_storage().is_err());
    }

    #[test]
    fn storage_validation_rejects_invalid_saved_algorithms() {
        let mut preferences = Preferences::default();
        preferences.saved_algorithms.push(SavedAlgorithm {
            id: "algorithm-1".to_string(),
            name: "Invalid".to_string(),
            category: "UNKNOWN".to_string(),
            puzzle_key: "333".to_string(),
            algorithm: "R U".to_string(),
            notes: String::new(),
            created_at_ms: 1,
            last_practiced_at_ms: None,
            due_at_ms: 1,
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
        });
        assert!(preferences.validate_for_storage().is_err());
    }

    #[test]
    fn default_palette_is_black_with_white_text() {
        let preferences = Preferences::default();
        assert_eq!(preferences.background_color, "#000000");
        assert_eq!(preferences.surface_color, "#111111");
        assert_eq!(preferences.text_color, "#ffffff");
        assert_eq!(preferences.timer_color, "#ffffff");
        assert_eq!(preferences.button_color, "#ffffff");
        assert_eq!(preferences.button_text_color, "#000000");
    }

    #[test]
    fn migrates_only_the_untouched_legacy_light_palette() {
        let mut preferences = Preferences::default();
        preferences.background_color = "#ffffff".to_string();
        preferences.surface_color = "#f4f4f4".to_string();
        preferences.text_color = "#111111".to_string();
        preferences.muted_color = "#666666".to_string();
        preferences.accent_color = "#111111".to_string();
        preferences.border_color = "#dedede".to_string();
        preferences.timer_color = "#111111".to_string();
        preferences.scramble_color = "#111111".to_string();
        preferences.timer_surface_color = "#f4f4f4".to_string();
        preferences.button_color = "#111111".to_string();
        preferences.button_text_color = "#ffffff".to_string();
        preferences.selection_color = "#e8e8e8".to_string();
        preferences.success_color = "#111111".to_string();
        preferences.warning_color = "#9a6700".to_string();
        preferences.danger_color = "#c23a3a".to_string();

        assert!(preferences.migrate_legacy_light_palette());
        assert_eq!(preferences.background_color, "#000000");
        assert_eq!(preferences.text_color, "#ffffff");
        assert_eq!(preferences.button_text_color, "#000000");
        assert!(!preferences.migrate_legacy_light_palette());
    }

    #[test]
    fn preserves_custom_colors_during_theme_migration() {
        let mut preferences = Preferences::default();
        preferences.background_color = "#ffffff".to_string();
        preferences.surface_color = "#f4f4f4".to_string();
        preferences.text_color = "#111111".to_string();
        preferences.muted_color = "#666666".to_string();
        preferences.accent_color = "#111111".to_string();
        preferences.border_color = "#dedede".to_string();
        preferences.timer_color = "#111111".to_string();
        preferences.scramble_color = "#111111".to_string();
        preferences.timer_surface_color = "#f4f4f4".to_string();
        preferences.button_color = "#111111".to_string();
        preferences.button_text_color = "#ffffff".to_string();
        preferences.selection_color = "#e8e8e8".to_string();
        preferences.success_color = "#111111".to_string();
        preferences.warning_color = "#9a6700".to_string();
        preferences.danger_color = "#c23a3a".to_string();
        preferences.accent_color = "#ff00ff".to_string();

        assert!(!preferences.migrate_legacy_light_palette());
        assert_eq!(preferences.accent_color, "#ff00ff");
    }

    #[test]
    fn legacy_preferences_receive_default_session_and_palette() {
        let json = r##"{"background_color":"#ffffff"}"##;
        let mut preferences: Preferences =
            serde_json::from_str(json).expect("legacy preferences should deserialize");
        assert!(preferences.migrate_legacy_light_palette());
        assert_eq!(preferences.background_color, "#000000");
        assert_eq!(preferences.text_color, "#ffffff");
        assert_eq!(preferences.active_session_id, "default");
        assert_eq!(preferences.active_puzzle_key, "333");
        assert_eq!(preferences.sessions.len(), 1);
        assert_eq!(preferences.sessions[0].name, "メイン");
        assert!(preferences.saved_scrambles.is_empty());
        assert!(preferences.saved_algorithms.is_empty());
        assert_eq!(preferences.timer_color, "#ffffff");
        assert_eq!(preferences.target_single_ms, None);
        assert_eq!(preferences.target_ao5_ms, None);
        assert_eq!(preferences.daily_solve_goal, 0);
        assert!(!preferences.inspection_vibration_enabled);
        assert!(!preferences.metronome_vibration_enabled);
        assert_eq!(preferences.metronome_bpm, 100);
        assert!(!preferences.show_scramble_diagram);
    }
}
