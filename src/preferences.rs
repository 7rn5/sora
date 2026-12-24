use crate::models::{SavedAlgorithm, SavedScramble, Session};
use serde::{Deserialize, Serialize};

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
}

impl Preferences {
    /// Migrates only the untouched original light palette to the current black-and-white default.
    /// User-selected palettes and custom colors are preserved.
    pub fn migrate_legacy_light_palette(&mut self) -> bool {
        let defaults = Self::default();
        let is_legacy_default =
            self.background_color == "#ffffff"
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
        let is_legacy_partial_background =
            self.background_color == "#ffffff"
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
            show_scramble_diagram: false,
            timer_background: None,
            image_orientation: "landscape".to_string(),
            sessions: vec![Session { id: "default".to_string(), name: "メイン".to_string(), created_at_ms: 0 }],
            saved_scrambles: Vec::new(),
            saved_algorithms: Vec::new(),
            active_session_id: "default".to_string(),
            active_puzzle_key: "333".to_string(),
            target_single_ms: None,
            target_ao5_ms: None,
            daily_solve_goal: 0,
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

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
        let mut preferences: Preferences = serde_json::from_str(json).expect("legacy preferences should deserialize");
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
