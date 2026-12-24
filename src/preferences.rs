use crate::models::{SavedScramble, Session};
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
    pub compact_mode: bool,
    pub show_scramble_diagram: bool,
    pub timer_background: Option<String>,
    pub image_orientation: String,
    pub sessions: Vec<Session>,
    pub saved_scrambles: Vec<SavedScramble>,
    pub active_session_id: String,
    pub active_puzzle_key: String,
    pub target_single_ms: Option<u64>,
    pub target_ao5_ms: Option<u64>,
    pub daily_solve_goal: u32,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            background_color: "#ffffff".to_string(),
            surface_color: "#f4f4f4".to_string(),
            text_color: "#111111".to_string(),
            muted_color: "#666666".to_string(),
            accent_color: "#111111".to_string(),
            border_color: "#dedede".to_string(),
            timer_color: "#111111".to_string(),
            scramble_color: "#111111".to_string(),
            timer_surface_color: "#f4f4f4".to_string(),
            button_color: "#111111".to_string(),
            button_text_color: "#ffffff".to_string(),
            selection_color: "#e8e8e8".to_string(),
            success_color: "#111111".to_string(),
            warning_color: "#9a6700".to_string(),
            danger_color: "#c23a3a".to_string(),
            inspection_enabled: false,
            inspection_vibration_enabled: false,
            compact_mode: false,
            show_scramble_diagram: false,
            timer_background: None,
            image_orientation: "landscape".to_string(),
            sessions: vec![Session { id: "default".to_string(), name: "メイン".to_string(), created_at_ms: 0 }],
            saved_scrambles: Vec::new(),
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
    fn legacy_preferences_receive_default_session_and_palette() {
        let json = r##"{"background_color":"#ffffff"}"##;
        let preferences: Preferences = serde_json::from_str(json).expect("legacy preferences should deserialize");
        assert_eq!(preferences.active_session_id, "default");
        assert_eq!(preferences.active_puzzle_key, "333");
        assert_eq!(preferences.sessions.len(), 1);
        assert_eq!(preferences.sessions[0].name, "メイン");
        assert!(preferences.saved_scrambles.is_empty());
        assert_eq!(preferences.timer_color, "#111111");
        assert_eq!(preferences.target_single_ms, None);
        assert_eq!(preferences.target_ao5_ms, None);
        assert_eq!(preferences.daily_solve_goal, 0);
        assert!(!preferences.inspection_vibration_enabled);
        assert!(!preferences.show_scramble_diagram);
    }
}
