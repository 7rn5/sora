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
    pub inspection_enabled: bool,
    pub compact_mode: bool,
    pub timer_background: Option<String>,
    pub image_orientation: String,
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
            inspection_enabled: false,
            compact_mode: false,
            timer_background: None,
            image_orientation: "landscape".to_string(),
        }
    }
}
