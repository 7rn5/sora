use crate::preferences::{Preferences, TimerElementPosition};
use std::collections::BTreeMap;

pub(super) fn timer_layout_style(preferences: &Preferences, key: &str) -> String {
    let fallback = TimerElementPosition { x: 50, y: 50 };
    let position = preferences.timer_layout.positions.get(key).copied().unwrap_or(fallback);
    format!("left:{}%;top:{}%;", position.x.min(100), position.y.min(100))
}

pub(super) fn timer_layout_preview_style(positions: &std::collections::BTreeMap<String, TimerElementPosition>, key: &str) -> String {
    let fallback = TimerElementPosition { x: 50, y: 50 };
    let position = positions.get(key).copied().unwrap_or(fallback);
    format!("left:{}%;top:{}%;", position.x.min(100), position.y.min(100))
}

