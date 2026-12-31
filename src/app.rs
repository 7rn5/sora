mod helpers;
mod keyboard;
mod layout;
mod liquid_glass;
mod navigation;
mod solve_actions;
use helpers::*;
use keyboard::{is_interactive_element, is_interactive_target};
use layout::{timer_layout_preview_style, timer_layout_style};
use liquid_glass::LiquidGlassCanvas;
use navigation::{mobile_nav_key_at_point, mobile_nav_key_from_event, MobileTabIcon};
use solve_actions::*;

use crate::export;
use crate::models::{BackupDocument, Penalty, SavedAlgorithm, SavedScramble, Session, Solve};
use crate::preferences::Preferences;
use crate::scramble::{self, PuzzleChoice, PUZZLES};
use crate::stats;
use crate::storage;
use crate::timer::{self, TimerPhase};
use crate::training::{self, ReviewGrade};
use leptos::prelude::*;
use wasm_bindgen::{closure::Closure, JsCast};
use web_sys::{Element, Event, FileReader, HtmlInputElement, KeyboardEvent, MouseEvent, PointerEvent};


thread_local! {
    static TIMER_TICK_CALLBACK: std::cell::RefCell<Option<Closure<dyn FnMut()>>> =
        const { std::cell::RefCell::new(None) };
}

#[component]
pub fn App(initial_solves: Vec<Solve>, loaded_preferences: Preferences) -> impl IntoView {
    let (solves, set_solves) = signal(initial_solves);
    let initial_puzzle = PUZZLES
        .iter()
        .copied()
        .find(|puzzle| puzzle.key == loaded_preferences.active_puzzle_key)
        .unwrap_or(PUZZLES[1]);
    let initial_single_goal =
        loaded_preferences.target_single_ms.map(timer::format_time_ms).unwrap_or_default();
    let initial_ao5_goal =
        loaded_preferences.target_ao5_ms.map(timer::format_time_ms).unwrap_or_default();
    let initial_daily_goal = if loaded_preferences.daily_solve_goal == 0 {
        String::new()
    } else {
        loaded_preferences.daily_solve_goal.to_string()
    };
    let (preferences, set_preferences) = signal(loaded_preferences);
    let (selected_puzzle, set_selected_puzzle) = signal(initial_puzzle);
    let (scramble, set_scramble) =
        signal("R U R' U' F2 D2 L U2 B' R2 F' D L2 U' B2 R' F2 U2 L' D2".to_string());
    let (scramble_history, set_scramble_history) = signal(vec![scramble.get_untracked()]);
    let (scramble_history_index, set_scramble_history_index) = signal(0_usize);
    let (phase, set_phase) = signal(TimerPhase::Idle);
    let (clock_timestamp_ms, set_clock_timestamp_ms) = signal(wall_clock_ms());
    let (metronome_beat, set_metronome_beat) = signal(0_u8);
    let (elapsed_ms, set_elapsed_ms) = signal(0.0_f64);
    let (phase_splits_ms, set_phase_splits_ms) = signal(Vec::<u64>::new());
    let (started_at, set_started_at) = signal(0.0_f64);
    let (inspection_started_at, set_inspection_started_at) = signal(0.0_f64);
    let (inspection_elapsed_ms, set_inspection_elapsed_ms) = signal(0.0_f64);
    let (armed_from_inspection, set_armed_from_inspection) = signal(false);
    let (armed_started_at_ms, set_armed_started_at_ms) = signal(0.0_f64);
    let (hold_ready, set_hold_ready) = signal(false);
    let (pointer_armed_id, set_pointer_armed_id) = signal(None::<i32>);
    let (pending_penalty, set_pending_penalty) = signal(Penalty::None);
    let (active_page, set_active_page) = signal(Page::Timer);
    let (page_slide_direction, set_page_slide_direction) = signal(1_i8);
    let (mobile_nav_pressed, set_mobile_nav_pressed) = signal(String::new());
    let (mobile_nav_drag_target, set_mobile_nav_drag_target) = signal(String::new());
    let (mobile_nav_pointer_id, set_mobile_nav_pointer_id) = signal(None::<i32>);
    let sidebar_expanded_by_default = false;
    let (sidebar_expanded, set_sidebar_expanded) = signal(sidebar_expanded_by_default);
    let (status_message, set_status_message) = signal("準備完了".to_string());
    let (solve_storage_error, set_solve_storage_error) = signal(None::<String>);
    let (preferences_storage_error, set_preferences_storage_error) = signal(None::<String>);
    let (storage_usage, set_storage_usage) = signal(None::<(u64, u64)>);
    {
        let set_usage = set_storage_usage;
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(usage) = storage::estimate_storage().await {
                set_usage.set(usage);
            }
        });
    }
    let (batch_count, set_batch_count) = signal(10_u32);
    let (batch_seed, set_batch_seed) = signal(String::new());
    let (custom_scramble_input, set_custom_scramble_input) = signal(String::new());
    let (saved_scramble_name, set_saved_scramble_name) = signal(String::new());
    let (algorithm_name, set_algorithm_name) = signal(String::new());
    let (algorithm_category, set_algorithm_category) = signal("OLL".to_string());
    let (algorithm_puzzle_key, set_algorithm_puzzle_key) = signal("333".to_string());
    let (algorithm_text, set_algorithm_text) = signal(String::new());
    let (algorithm_notes, set_algorithm_notes) = signal(String::new());
    let (editing_algorithm_id, set_editing_algorithm_id) = signal(None::<String>);
    let (algorithm_search, set_algorithm_search) = signal(String::new());
    let (show_algorithm_library_answers, set_show_algorithm_library_answers) = signal(false);
    let (algorithm_category_filter, set_algorithm_category_filter) = signal("all".to_string());
    let (algorithm_due_filter, set_algorithm_due_filter) = signal("all".to_string());
    let (practice_algorithm_id, set_practice_algorithm_id) = signal(None::<String>);
    let (practice_started_at_ms, set_practice_started_at_ms) = signal(None::<u64>);
    let (practice_algorithm_revealed, set_practice_algorithm_revealed) = signal(false);
    let (batch_results, set_batch_results) = signal(Vec::<String>::new());
    let (preview_large, set_preview_large) = signal(false);
    let (selected_timer_layout_item, set_selected_timer_layout_item) = signal("scramble".to_string());
    let (layout_preview_positions, set_layout_preview_positions) = signal(preferences.get_untracked().timer_layout.positions.clone());
    let (layout_preview_dragging, set_layout_preview_dragging) = signal(None::<(String, i32, f64, f64)>);
    let (preview_position, set_preview_position) = signal(None::<(i32, i32)>);
    let (preview_drag, set_preview_drag) = signal(None::<(i32, i32, i32, f64, f64)>);
    let (new_session_name, set_new_session_name) = signal(String::new());
    let (rename_session_name, set_rename_session_name) = signal(String::new());
    let (merge_source_session_id, set_merge_source_session_id) = signal(String::new());
    let (split_session_name, set_split_session_name) = signal(String::new());
    let (split_session_count, set_split_session_count) = signal("20".to_string());
    let (manual_time, set_manual_time) = signal(String::new());
    let (editing_solve_id, set_editing_solve_id) = signal(None::<u64>);
    let (solve_search, set_solve_search) = signal(String::new());
    let (solve_sort, set_solve_sort) = signal("newest".to_string());
    let (solve_penalty_filter, set_solve_penalty_filter) = signal("all".to_string());
    let (solve_date_filter, set_solve_date_filter) = signal("all".to_string());
    let (solve_date_from, set_solve_date_from) = signal(String::new());
    let (solve_date_to, set_solve_date_to) = signal(String::new());
    let (stats_scope, set_stats_scope) = signal("session".to_string());
    let (custom_average_count, set_custom_average_count) = signal("25".to_string());
    let (history_page, set_history_page) = signal(0_usize);
    let (selected_solve_ids, set_selected_solve_ids) =
        signal(std::collections::HashSet::<u64>::new());
    let (bulk_target_session_id, set_bulk_target_session_id) = signal(String::new());
    let (last_deleted_solves, set_last_deleted_solves) = signal(Vec::<Solve>::new());
    let (distribution_bucket_ms, set_distribution_bucket_ms) = signal(5_000_u64);
    // The scramble diagram is always visible on the timer page.
    let (target_single_input, set_target_single_input) = signal(initial_single_goal);
    let (target_ao5_input, set_target_ao5_input) = signal(initial_ao5_goal);
    let (daily_solve_goal_input, set_daily_solve_goal_input) = signal(initial_daily_goal);

    let tick_phase = phase;
    let tick_elapsed = set_elapsed_ms;
    let tick_inspection_elapsed = set_inspection_elapsed_ms;
    let tick_previous_inspection_elapsed = inspection_elapsed_ms;
    let tick_inspection_started = inspection_started_at;
    let tick_armed_started_at = armed_started_at_ms;
    let tick_armed_from_inspection = armed_from_inspection;
    let tick_hold_ready = hold_ready;
    let tick_set_hold_ready = set_hold_ready;
    let tick_set_status_message = set_status_message;
    let tick_scramble = scramble;
    let tick_selected_puzzle = selected_puzzle;
    let tick_preferences = preferences;
    let tick_solves = solves;
    let tick_set_solves = set_solves;
    let tick_set_phase = set_phase;
    let tick_set_pending = set_pending_penalty;
    let tick_started_at = started_at;
    let tick_set_metronome_beat = set_metronome_beat;
    let tick_set_clock_timestamp_ms = set_clock_timestamp_ms;
    let mut last_clock_check = browser_now();
    let mut last_clock_bucket = wall_clock_ms() / 5_000;
    let mut last_metronome_beat = None::<u64>;
    let interval_callback = Closure::wrap(Box::new(move || {
        let now = browser_now();
        if now - last_clock_check >= 5_000.0 {
            let wall_now = wall_clock_ms();
            let clock_bucket = wall_now / 5_000;
            if clock_bucket != last_clock_bucket {
                tick_set_clock_timestamp_ms.set(wall_now);
                last_clock_bucket = clock_bucket;
            }
            last_clock_check = now;
        }
        match tick_phase.get_untracked() {
            TimerPhase::Running => {
                let elapsed = timer::elapsed_since(tick_started_at.get_untracked(), now);
                tick_elapsed.set(elapsed);
                let current_preferences = tick_preferences.get_untracked();
                if current_preferences.metronome_vibration_enabled {
                    let bpm = current_preferences.metronome_bpm.clamp(30, 240);
                    let beat_duration_ms = 60_000.0 / f64::from(bpm);
                    let beat = (elapsed / beat_duration_ms).floor() as u64;
                    if last_metronome_beat != Some(beat) {
                        if let Some(window) = web_sys::window() {
                            let duration = if beat % 4 == 0 { 35 } else { 20 };
                            let _ = window.navigator().vibrate_with_duration(duration);
                        }
                        last_metronome_beat = Some(beat);
                        tick_set_metronome_beat.set((beat % 4) as u8);
                    }
                } else {
                    last_metronome_beat = None;
                    tick_set_metronome_beat.set(0);
                }
            }
            TimerPhase::Armed => {
                if tick_armed_from_inspection.get_untracked() {
                    let previous_spent = tick_previous_inspection_elapsed.get_untracked();
                    let spent = timer::elapsed_since(tick_inspection_started.get_untracked(), now);
                    if tick_preferences.get_untracked().inspection_vibration_enabled {
                        let vibration_duration = if previous_spent < 12_000.0 && spent >= 12_000.0 {
                            Some(80)
                        } else if previous_spent < 8_000.0 && spent >= 8_000.0 {
                            Some(45)
                        } else {
                            None
                        };
                        if let (Some(duration), Some(window)) = (vibration_duration, web_sys::window()) {
                            let _ = window.navigator().vibrate_with_duration(duration);
                        }
                    }
                    tick_inspection_elapsed.set(spent);
                    if spent >= 17_000.0 {
                        append_solve(
                            tick_solves,
                            tick_set_solves,
                            set_solve_storage_error,
                            0,
                            tick_scramble.get_untracked(),
                            tick_selected_puzzle.get_untracked().key.to_string(),
                            tick_preferences.get_untracked().active_session_id.clone(),
                            Penalty::Dnf,
                            Vec::new(),
                        );
                        tick_set_pending.set(Penalty::Dnf);
                        tick_set_phase.set(TimerPhase::Stopped);
                        tick_set_hold_ready.set(false);
                        tick_set_status_message.set("インスペクション DNF".to_string());
                    }
                }

                if tick_phase.get_untracked() == TimerPhase::Armed {
                    let ready = timer::hold_is_ready(tick_armed_started_at.get_untracked(), now);
                    if tick_hold_ready.get_untracked() != ready {
                        tick_set_hold_ready.set(ready);
                        if ready {
                            tick_set_status_message.set("準備完了・離すと計測開始".to_string());
                        }
                    }
                }
            }
            TimerPhase::Inspection => {
                last_metronome_beat = None;
                tick_set_metronome_beat.set(0);
                let previous_spent = tick_previous_inspection_elapsed.get_untracked();
                let spent = timer::elapsed_since(tick_inspection_started.get_untracked(), now);
                if tick_preferences.get_untracked().inspection_vibration_enabled {
                    let vibration_duration = if previous_spent < 12_000.0 && spent >= 12_000.0 {
                        Some(80)
                    } else if previous_spent < 8_000.0 && spent >= 8_000.0 {
                        Some(45)
                    } else {
                        None
                    };
                    if let (Some(duration), Some(window)) = (vibration_duration, web_sys::window())
                    {
                        let _ = window.navigator().vibrate_with_duration(duration);
                    }
                }
                tick_inspection_elapsed.set(spent);
                if spent >= 17_000.0 {
                    append_solve(
                        tick_solves,
                        tick_set_solves,
                        set_solve_storage_error,
                        0,
                        tick_scramble.get_untracked(),
                        tick_selected_puzzle.get_untracked().key.to_string(),
                        tick_preferences.get_untracked().active_session_id.clone(),
                        Penalty::Dnf,
                        Vec::new(),
                    );
                    tick_set_pending.set(Penalty::Dnf);
                    tick_set_phase.set(TimerPhase::Stopped);
                    tick_set_status_message.set("インスペクション DNF".to_string());
                }
            }
            _ => {
                last_metronome_beat = None;
                tick_set_metronome_beat.set(0);
            }
        }
        if let Some(window) = web_sys::window() {
            let next_delay = timer::refresh_interval_ms(tick_phase.get_untracked());
            TIMER_TICK_CALLBACK.with(|stored| {
                if let Some(callback) = stored.borrow().as_ref() {
                    let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
                        callback.as_ref().unchecked_ref(),
                        next_delay,
                    );
                }
            });
        }
    }) as Box<dyn FnMut()>);

    TIMER_TICK_CALLBACK.with(|stored| {
        *stored.borrow_mut() = Some(interval_callback);
    });
    if let Some(window) = web_sys::window() {
        let initial_delay = timer::refresh_interval_ms(phase.get_untracked());
        TIMER_TICK_CALLBACK.with(|stored| {
            if let Some(callback) = stored.borrow().as_ref() {
                let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
                    callback.as_ref().unchecked_ref(),
                    initial_delay,
                );
            }
        });
    }

    {
        let initial_puzzle = selected_puzzle.get_untracked();
        let initial_scramble = set_scramble;
        let initial_history = set_scramble_history;
        let initial_history_index = set_scramble_history_index;
        let initial_status = set_status_message;
        wasm_bindgen_futures::spawn_local(async move {
            match crate::scramble_worker::generate_initial(initial_puzzle).await {
                Ok(next) => {
                    initial_scramble.set(next.clone());
                    initial_history.set(vec![next]);
                    initial_history_index.set(0);
                    initial_status.set("スクランブルを生成しました".to_string());
                }
                Err(error) => {
                    web_sys::console::error_1(&error.clone().into());
                    initial_status.set(format!("スクランブル生成エラー: {error}"));
                }
            }
        });
    }

    // Advance to the next scramble immediately after a timed solve is recorded.
    // generate_next consumes the prefetch queue when available and replenishes it in the background.
    let advance_scramble = move || {
        let choice = selected_puzzle.get_untracked();
        let current_scramble_history = scramble_history;
        let set_history = set_scramble_history;
        let history_index = scramble_history_index;
        let set_history_index = set_scramble_history_index;
        let set_next_scramble = set_scramble;

        wasm_bindgen_futures::spawn_local(async move {
            match crate::scramble_worker::generate_next(choice).await {
                Ok(next) => {
                    let mut history = current_scramble_history.get_untracked();
                    let current_index = history_index.get_untracked();
                    history.truncate(current_index.saturating_add(1));
                    history.push(next.clone());
                    if history.len() > 100 {
                        history.remove(0);
                    }
                    set_history_index.set(history.len().saturating_sub(1));
                    set_history.set(history);
                    set_next_scramble.set(next);
                }
                Err(error) => {
                    web_sys::console::error_1(&error.clone().into());
                    set_status_message.set(format!("次のスクランブル生成に失敗しました: {error}"));
                }
            }
        });
    };

    let navigate = move |page: Page| {
        let page_index = |page: Page| match page {
            Page::Timer => 0,
            Page::Times | Page::Sessions | Page::Statistics => 1,
            Page::ScrambleInput | Page::ScrambleLibrary | Page::AlgorithmTrainer => 2,
            Page::ScrambleGenerator | Page::Tools => 3,
            Page::Settings | Page::TimerLayout => 4,
        };
        let previous_index = page_index(active_page.get_untracked());
        let next_index = page_index(page);
        if next_index != previous_index {
            set_page_slide_direction.set(if next_index > previous_index { 1 } else { -1 });
        }
        set_editing_solve_id.set(None);
        set_manual_time.set(String::new());
        set_active_page.set(page);
        if page == Page::Settings {
            let current = preferences.get_untracked();
            set_target_single_input
                .set(current.target_single_ms.map(timer::format_time_ms).unwrap_or_default());
            set_target_ao5_input
                .set(current.target_ao5_ms.map(timer::format_time_ms).unwrap_or_default());
            set_daily_solve_goal_input.set(if current.daily_solve_goal == 0 {
                String::new()
            } else {
                current.daily_solve_goal.to_string()
            });
            set_preview_large.set(false);
            set_preview_position.set(None);
        }
        if page == Page::TimerLayout {
            set_layout_preview_positions.set(preferences.get_untracked().timer_layout.positions.clone());
            set_layout_preview_dragging.set(None);
        }
    };

    let save_single_goal = move |_| {
        let raw = target_single_input.get_untracked();
        let parsed =
            if raw.trim().is_empty() { Ok(None) } else { timer::parse_time_ms(&raw).map(Some) };
        match parsed {
            Ok(target) => {
                update_preferences(
                    preferences,
                    set_preferences,
                    set_preferences_storage_error,
                    |current| current.target_single_ms = target,
                );
                set_status_message.set(if target.is_some() {
                    "目標シングルを保存しました".to_string()
                } else {
                    "目標シングルを解除しました".to_string()
                });
            }
            Err(error) => set_status_message.set(error),
        }
    };

    let save_ao5_goal = move |_| {
        let raw = target_ao5_input.get_untracked();
        let parsed =
            if raw.trim().is_empty() { Ok(None) } else { timer::parse_time_ms(&raw).map(Some) };
        match parsed {
            Ok(target) => {
                update_preferences(
                    preferences,
                    set_preferences,
                    set_preferences_storage_error,
                    |current| current.target_ao5_ms = target,
                );
                set_status_message.set(if target.is_some() {
                    "目標AO5を保存しました".to_string()
                } else {
                    "目標AO5を解除しました".to_string()
                });
            }
            Err(error) => set_status_message.set(error),
        }
    };

    let save_daily_solve_goal = move |_| {
        let raw = daily_solve_goal_input.get_untracked();
        let parsed = if raw.trim().is_empty() {
            Ok(0)
        } else {
            raw.trim()
                .parse::<u32>()
                .map_err(|_| "1日の目標は1〜500の整数で入力してください。".to_string())
                .and_then(|goal| {
                    if (1..=500).contains(&goal) {
                        Ok(goal)
                    } else {
                        Err("1日の目標は1〜500の範囲で入力してください。".to_string())
                    }
                })
        };
        match parsed {
            Ok(goal) => {
                update_preferences(
                    preferences,
                    set_preferences,
                    set_preferences_storage_error,
                    |current| current.daily_solve_goal = goal,
                );
                set_status_message.set(if goal == 0 {
                    "1日の目標試技数を解除しました".to_string()
                } else {
                    format!("1日の目標を{}回に設定しました", goal)
                });
            }
            Err(error) => set_status_message.set(error),
        }
    };

    let stop_timer = move || {
        if phase.get_untracked() != TimerPhase::Running {
            return;
        }
        let now = browser_now();
        if !timer::stop_is_allowed(started_at.get_untracked(), now) {
            return;
        }
        let duration = timer::elapsed_since(started_at.get_untracked(), now) as u64;
        set_hold_ready.set(false);
        if duration == 0 {
            set_elapsed_ms.set(0.0);
            set_phase.set(TimerPhase::Stopped);
            set_status_message.set("0秒の記録は保存できません".to_string());
            return;
        }
        let is_new_personal_best = append_solve(
            solves,
            set_solves,
            set_solve_storage_error,
            duration,
            scramble.get_untracked(),
            selected_puzzle.get_untracked().key.to_string(),
            preferences.get_untracked().active_session_id.clone(),
            pending_penalty.get_untracked(),
            phase_splits_ms.get_untracked(),
        );
        set_elapsed_ms.set(duration as f64);
        set_phase.set(TimerPhase::Stopped);
        advance_scramble();
        set_status_message.set(if is_new_personal_best {
            "自己ベスト更新！".to_string()
        } else {
            "タイムを記録しました".to_string()
        });
    };

    let release_hold = move || {
        if phase.get_untracked() != TimerPhase::Armed {
            return;
        }
        let now = browser_now();
        let hold_elapsed = timer::elapsed_since(armed_started_at_ms.get_untracked(), now);
        set_hold_ready.set(false);

        if hold_elapsed < timer::HOLD_DURATION_MS {
            set_phase.set(if armed_from_inspection.get_untracked() {
                TimerPhase::Inspection
            } else {
                TimerPhase::Stopped
            });
            set_status_message.set("長押しが短いため開始しませんでした（400ms以上必要）".to_string());
            return;
        }

        if armed_from_inspection.get_untracked() {
            let spent = timer::elapsed_since(inspection_started_at.get_untracked(), now);
            let penalty = timer::inspection_penalty(spent);
            if penalty == Penalty::Dnf {
                append_solve(
                    solves,
                    set_solves,
                    set_solve_storage_error,
                    0,
                    scramble.get_untracked(),
                    selected_puzzle.get_untracked().key.to_string(),
                    preferences.get_untracked().active_session_id.clone(),
                    Penalty::Dnf,
                    Vec::new(),
                );
                set_phase.set(TimerPhase::Stopped);
                set_pending_penalty.set(Penalty::Dnf);
                set_status_message.set("インスペクション DNF".to_string());
            } else {
                start_timer(
                    set_phase,
                    set_started_at,
                    set_elapsed_ms,
                    set_pending_penalty,
                    penalty,
                    set_phase_splits_ms,
                );
                set_status_message.set(if penalty == Penalty::PlusTwo {
                    "計測中 · +2".to_string()
                } else {
                    "計測中".to_string()
                });
            }
        } else if preferences.get_untracked().inspection_enabled {
            set_inspection_started_at.set(now);
            set_inspection_elapsed_ms.set(0.0);
            set_phase.set(TimerPhase::Inspection);
            set_status_message.set("インスペクション".to_string());
        } else {
            start_timer(
                set_phase,
                set_started_at,
                set_elapsed_ms,
                set_pending_penalty,
                Penalty::None,
                set_phase_splits_ms,
            );
            set_status_message.set("計測中".to_string());
        }
    };

    let on_key_down = move |event: KeyboardEvent| {
        if phase.get_untracked() == TimerPhase::Running {
            if !event.repeat()
                && (event.ctrl_key() || event.meta_key())
                && event.code() == "Enter"
            {
                event.prevent_default();
                match record_phase_split(phase, started_at, phase_splits_ms, set_phase_splits_ms) {
                    Ok(count) => set_status_message.set(format!("第{}区間を記録しました", count)),
                    Err(message) => set_status_message.set(message.to_string()),
                }
                return;
            }

            if event.repeat()
                || matches!(
                    event.code().as_str(),
                    "ShiftLeft" | "ShiftRight" | "ControlLeft" | "ControlRight"
                        | "AltLeft" | "AltRight" | "MetaLeft" | "MetaRight"
                )
            {
                return;
            }
            event.prevent_default();
            stop_timer();
            return;
        }

        if is_interactive_target(&event) {
            return;
        }

        if event.alt_key()
            && !event.repeat()
            && matches!(event.code().as_str(), "ArrowLeft" | "ArrowRight")
        {
            if matches!(phase.get_untracked(), TimerPhase::Armed | TimerPhase::Inspection) {
                return;
            }
            let history = scramble_history.get_untracked();
            let index = scramble_history_index.get_untracked();
            let next_index = if event.code() == "ArrowLeft" {
                index.saturating_sub(1)
            } else {
                (index + 1).min(history.len().saturating_sub(1))
            };
            if let Some(previous) = history.get(next_index) {
                set_scramble_history_index.set(next_index);
                set_scramble.set(previous.clone());
                set_status_message.set("スクランブル履歴を切り替えました".to_string());
            }
            event.prevent_default();
            return;
        }

        if (event.ctrl_key() || event.meta_key())
            && !event.repeat()
            && matches!(
                event.code().as_str(),
                "Digit1" | "Digit2" | "Digit3" | "Numpad1" | "Numpad2" | "Numpad3"
            )
        {
            if !matches!(phase.get_untracked(), TimerPhase::Armed | TimerPhase::Inspection) {
                let penalty = match event.code().as_str() {
                    "Digit1" | "Numpad1" => Penalty::None,
                    "Digit2" | "Numpad2" => Penalty::PlusTwo,
                    _ => Penalty::Dnf,
                };
                let active_session_id = preferences.get_untracked().active_session_id;
                let active_puzzle_key = selected_puzzle.get_untracked().key;
                let latest_id = solves
                    .get_untracked()
                    .iter()
                    .rev()
                    .find(|solve| {
                        solve.session_id == active_session_id
                            && solve.puzzle_key == active_puzzle_key
                    })
                    .map(|solve| solve.id);
                if let Some(solve_id) = latest_id {
                    update_solve_penalty(solves, set_solves, set_solve_storage_error, solve_id, penalty);
                    let penalty_label = match penalty {
                        Penalty::None => "OK",
                        Penalty::PlusTwo => "+2",
                        Penalty::Dnf => "DNF",
                    };
                    set_status_message.set(format!("直近の記録に{}を設定しました", penalty_label));
                } else {
                    set_status_message.set("変更できる記録がありません".to_string());
                }
            }
            event.prevent_default();
            return;
        }

        if event.code() != "Space" || event.repeat() {
            return;
        }
        event.prevent_default();
        match phase.get_untracked() {
            TimerPhase::Idle | TimerPhase::Stopped | TimerPhase::Inspection => {
                set_armed_from_inspection.set(phase.get_untracked() == TimerPhase::Inspection);
                set_armed_started_at_ms.set(browser_now());
                set_hold_ready.set(false);
                set_phase.set(TimerPhase::Armed);
                set_status_message.set("400ms以上押し続けて、準備完了後に離してください".to_string());
            }
            TimerPhase::Armed | TimerPhase::Running => {}
        }
    };
    let on_key_up = move |event: KeyboardEvent| {
        if event.code() != "Space"
            || phase.get_untracked() != TimerPhase::Armed
            || pointer_armed_id.get_untracked().is_some()
        {
            return;
        }
        event.prevent_default();
        release_hold();
    };

    let previous_scramble = move |_| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            return;
        }
        let history = scramble_history.get_untracked();
        let index = scramble_history_index.get_untracked();
        if index > 0 {
            let next_index = index - 1;
            if let Some(previous) = history.get(next_index) {
                set_scramble_history_index.set(next_index);
                set_scramble.set(previous.clone());
                set_status_message.set("前のスクランブル".to_string());
            }
        }
    };
    let generate_next = move |_: web_sys::MouseEvent| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中はスクランブルを変更できません".to_string());
            return;
        }
        let choice = selected_puzzle.get_untracked();
        let history_signal = set_scramble_history;
        let history_index_signal = scramble_history_index;
        let set_history_index_signal = set_scramble_history_index;
        let scramble_signal = set_scramble;
        let set_phase_signal = set_phase;
        let set_elapsed_signal = set_elapsed_ms;
        let set_inspection_signal = set_inspection_elapsed_ms;
        let set_penalty_signal = set_pending_penalty;
        let set_status = set_status_message;
        set_status.set("スクランブルを生成中…".to_string());
        wasm_bindgen_futures::spawn_local(async move {
            match crate::scramble_worker::generate_next(choice).await {
                Ok(next) => {
                    let mut history = scramble_history.get_untracked();
                    let current_index = history_index_signal.get_untracked();
                    history.truncate(current_index.saturating_add(1));
                    history.push(next.clone());
                    if history.len() > 100 {
                        history.remove(0);
                    }
                    set_history_index_signal.set(history.len().saturating_sub(1));
                    history_signal.set(history);
                    scramble_signal.set(next);
                    set_phase_signal.set(TimerPhase::Idle);
                    set_elapsed_signal.set(0.0);
                    set_inspection_signal.set(0.0);
                    set_penalty_signal.set(Penalty::None);
                    set_status.set("新しいスクランブル".to_string());
                }
                Err(error) => {
                    web_sys::console::error_1(&error.clone().into());
                    set_status.set(format!("スクランブル生成エラー: {error}"));
                }
            }
        });
    };

    let select_puzzle = move |choice: PuzzleChoice| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中は種目を変更できません".to_string());
            return;
        }
        set_selected_solve_ids.set(std::collections::HashSet::new());
        set_bulk_target_session_id.set(String::new());
        set_selected_puzzle.set(choice);
        update_preferences(
            preferences,
            set_preferences,
            set_preferences_storage_error,
            |current| current.active_puzzle_key = choice.key.to_string(),
        );
        set_status_message.set("種目を変更しました。スクランブルを生成中…".to_string());
        let set_scramble_signal = set_scramble;
        let set_history_signal = set_scramble_history;
        let set_history_index_signal = set_scramble_history_index;
        let set_phase_signal = set_phase;
        let set_elapsed_signal = set_elapsed_ms;
        let set_inspection_signal = set_inspection_elapsed_ms;
        let set_penalty_signal = set_pending_penalty;
        let set_status = set_status_message;
        wasm_bindgen_futures::spawn_local(async move {
            match crate::scramble_worker::generate_next(choice).await {
                Ok(next) => {
                    set_history_signal.set(vec![next.clone()]);
                    set_history_index_signal.set(0);
                    set_scramble_signal.set(next);
                    set_phase_signal.set(TimerPhase::Idle);
                    set_elapsed_signal.set(0.0);
                    set_inspection_signal.set(0.0);
                    set_penalty_signal.set(Penalty::None);
                    set_status.set("種目を変更しました".to_string());
                }
                Err(error) => {
                    web_sys::console::error_1(&error.clone().into());
                    set_status.set(format!("スクランブル生成エラー: {error}"));
                }
            }
        });
    };

    let apply_custom_scramble = move |_| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中はスクランブルを変更できません".to_string());
            return;
        }
        let custom = custom_scramble_input.get_untracked().trim().to_string();
        match scramble::validate_scramble(selected_puzzle.get_untracked(), &custom) {
            Ok(()) => {
                let mut history = scramble_history.get_untracked();
                let current_index = scramble_history_index.get_untracked();
                history.truncate(current_index.saturating_add(1));
                history.push(custom.clone());
                if history.len() > 100 {
                    history.remove(0);
                }
                set_scramble_history_index.set(history.len().saturating_sub(1));
                set_scramble_history.set(history);
                set_scramble.set(custom);
                set_phase.set(TimerPhase::Idle);
                set_elapsed_ms.set(0.0);
                set_inspection_elapsed_ms.set(0.0);
                set_pending_penalty.set(Penalty::None);
                set_custom_scramble_input.set(String::new());
                set_status_message.set("カスタムスクランブルを適用しました".to_string());
                set_active_page.set(Page::Timer);
            }
            Err(error) => set_status_message.set(error),
        }
    };

    let save_custom_scramble = move |_| {
        let algorithm = custom_scramble_input.get_untracked().trim().to_string();
        match scramble::validate_scramble(selected_puzzle.get_untracked(), &algorithm) {
            Ok(()) => {
                let mut current = preferences.get_untracked();
                if current.saved_scrambles.len() >= 100 {
                    set_status_message.set("保存できるスクランブルは最大100件です".to_string());
                    return;
                }
                let typed_name =
                    saved_scramble_name.get_untracked().trim().chars().take(40).collect::<String>();
                let name = if typed_name.is_empty() {
                    format!("保存スクランブル {}", current.saved_scrambles.len() + 1)
                } else {
                    typed_name
                };
                let created_at_ms = wall_clock_ms();
                let id = format!("scramble-{created_at_ms}-{}", current.saved_scrambles.len());
                current.saved_scrambles.push(SavedScramble {
                    id,
                    name: name.clone(),
                    puzzle_key: selected_puzzle.get_untracked().key.to_string(),
                    algorithm,
                    created_at_ms,
                });
                let saved_items = current.saved_scrambles.clone();
                update_preferences(
                    preferences,
                    set_preferences,
                    set_preferences_storage_error,
                    |stored| {
                        stored.saved_scrambles = saved_items;
                    },
                );
                set_saved_scramble_name.set(String::new());
                set_status_message.set(format!("{}をライブラリに保存しました", name));
            }
            Err(error) => set_status_message.set(error),
        }
    };

    let apply_saved_scramble = move |saved: SavedScramble| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中はスクランブルを変更できません".to_string());
            return;
        }
        let Some(choice) = PUZZLES.iter().copied().find(|choice| choice.key == saved.puzzle_key)
        else {
            set_status_message.set("保存された種目は現在利用できません".to_string());
            return;
        };
        match scramble::validate_scramble(choice, &saved.algorithm) {
            Ok(()) => {
                set_selected_puzzle.set(choice);
                crate::scramble_worker::start_prefetch(choice);
                update_preferences(
                    preferences,
                    set_preferences,
                    set_preferences_storage_error,
                    |current| current.active_puzzle_key = choice.key.to_string(),
                );
                let mut history = scramble_history.get_untracked();
                let current_index = scramble_history_index.get_untracked();
                history.truncate(current_index.saturating_add(1));
                history.push(saved.algorithm.clone());
                if history.len() > 100 {
                    history.remove(0);
                }
                set_scramble_history_index.set(history.len().saturating_sub(1));
                set_scramble_history.set(history);
                set_scramble.set(saved.algorithm);
                set_phase.set(TimerPhase::Idle);
                set_elapsed_ms.set(0.0);
                set_inspection_elapsed_ms.set(0.0);
                set_pending_penalty.set(Penalty::None);
                set_active_page.set(Page::Timer);
                set_status_message.set(format!("{}を適用しました", saved.name));
            }
            Err(error) => set_status_message.set(format!("保存データを適用できません: {error}")),
        }
    };

    let delete_saved_scramble = move |saved_id: String| {
        update_preferences(
            preferences,
            set_preferences,
            set_preferences_storage_error,
            |current| {
                current.saved_scrambles.retain(|saved| saved.id != saved_id);
            },
        );
        set_status_message.set("保存スクランブルを削除しました".to_string());
    };

    let save_algorithm = move |_: web_sys::MouseEvent| {
        let name = algorithm_name.get_untracked().trim().chars().take(48).collect::<String>();
        let category =
            algorithm_category.get_untracked().trim().chars().take(16).collect::<String>();
        let puzzle_key = algorithm_puzzle_key.get_untracked();
        let algorithm = algorithm_text.get_untracked().trim().to_string();
        let notes = algorithm_notes.get_untracked().trim().chars().take(500).collect::<String>();

        if name.is_empty() || category.is_empty() || algorithm.is_empty() {
            set_status_message
                .set("ケース名・カテゴリ・アルゴリズムを入力してください".to_string());
            return;
        }
        if algorithm.chars().count() > 256 {
            set_status_message.set("アルゴリズムは256文字以内にしてください".to_string());
            return;
        }
        let Some(choice) = PUZZLES.iter().copied().find(|puzzle| puzzle.key == puzzle_key) else {
            set_status_message.set("種目が見つかりません".to_string());
            return;
        };
        if let Err(error) = scramble::validate_scramble(choice, &algorithm) {
            set_status_message.set(format!("アルゴリズムを検証できません: {error}"));
            return;
        }

        let mut current = preferences.get_untracked();
        if let Some(editing_id) = editing_algorithm_id.get_untracked() {
            let Some(existing) =
                current.saved_algorithms.iter_mut().find(|saved| saved.id == editing_id)
            else {
                set_status_message.set("編集対象のアルゴリズムが見つかりません".to_string());
                set_editing_algorithm_id.set(None);
                return;
            };
            existing.name = name.clone();
            existing.category = category;
            existing.puzzle_key = puzzle_key;
            existing.algorithm = algorithm;
            existing.notes = notes;
            let saved_algorithms = current.saved_algorithms.clone();
            update_preferences(
                preferences,
                set_preferences,
                set_preferences_storage_error,
                |stored| {
                    stored.saved_algorithms = saved_algorithms;
                },
            );
            set_editing_algorithm_id.set(None);
            set_algorithm_name.set(String::new());
            set_algorithm_text.set(String::new());
            set_algorithm_notes.set(String::new());
            set_status_message
                .set(format!("「{}」を更新しました。復習履歴は保持されています", name));
            return;
        }
        if current.saved_algorithms.len() >= 500 {
            set_status_message.set("アルゴリズムは最大500件まで保存できます".to_string());
            return;
        }
        let created_at_ms = wall_clock_ms();
        let mut suffix = current.saved_algorithms.len();
        let id = loop {
            let candidate = format!("algorithm-{created_at_ms}-{suffix}");
            if !current.saved_algorithms.iter().any(|saved| saved.id == candidate) {
                break candidate;
            }
            suffix += 1;
        };
        current.saved_algorithms.push(SavedAlgorithm {
            id,
            name: name.clone(),
            category,
            puzzle_key,
            algorithm,
            notes,
            created_at_ms,
            last_practiced_at_ms: None,
            due_at_ms: created_at_ms,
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
        let saved_algorithms = current.saved_algorithms.clone();
        update_preferences(preferences, set_preferences, set_preferences_storage_error, |stored| {
            stored.saved_algorithms = saved_algorithms;
        });
        set_editing_algorithm_id.set(None);
        set_algorithm_name.set(String::new());
        set_algorithm_text.set(String::new());
        set_algorithm_notes.set(String::new());
        set_status_message.set(format!("「{}」をアルゴリズムライブラリに保存しました", name));
    };

    let edit_algorithm = move |algorithm_id: String| {
        let algorithm = preferences
            .get_untracked()
            .saved_algorithms
            .into_iter()
            .find(|saved| saved.id == algorithm_id);
        if let Some(algorithm) = algorithm {
            set_editing_algorithm_id.set(Some(algorithm.id));
            set_algorithm_name.set(algorithm.name);
            set_algorithm_category.set(algorithm.category);
            set_algorithm_puzzle_key.set(algorithm.puzzle_key);
            set_algorithm_text.set(algorithm.algorithm);
            set_algorithm_notes.set(algorithm.notes);
            set_status_message.set("アルゴリズムを編集中です。復習履歴は保持されます".to_string());
        } else {
            set_status_message.set("編集対象のアルゴリズムが見つかりません".to_string());
        }
    };
    let cancel_algorithm_edit = move |_: web_sys::MouseEvent| {
        set_editing_algorithm_id.set(None);
        set_algorithm_name.set(String::new());
        set_algorithm_category.set("OLL".to_string());
        set_algorithm_puzzle_key.set("333".to_string());
        set_algorithm_text.set(String::new());
        set_algorithm_notes.set(String::new());
        set_status_message.set("アルゴリズムの編集をキャンセルしました".to_string());
    };

    let filtered_algorithms = move || {
        let query = algorithm_search.get().trim().to_lowercase();
        let category = algorithm_category_filter.get();
        let due_filter = algorithm_due_filter.get();
        let now = clock_timestamp_ms.get();
        let mut items = preferences.get().saved_algorithms;
        items.retain(|item| {
            (category == "all" || item.category == category)
                && (due_filter == "all"
                    || (due_filter == "due" && item.due_at_ms <= now)
                    || (due_filter == "scheduled" && item.due_at_ms > now))
                && (query.is_empty()
                    || item.name.to_lowercase().contains(&query)
                    || item.algorithm.to_lowercase().contains(&query)
                    || item.notes.to_lowercase().contains(&query))
        });
        items.sort_by_key(|item| (item.due_at_ms > now, item.due_at_ms, item.name.to_lowercase()));
        items
    };

    let due_algorithm_count = move || {
        let now = clock_timestamp_ms.get();
        preferences
            .get()
            .saved_algorithms
            .iter()
            .filter(|algorithm| algorithm.due_at_ms <= now)
            .count()
    };
    let algorithm_training_progress =
        move || training::progress(&preferences.get().saved_algorithms);
    let algorithm_review_summary = move || {
        let algorithms = preferences.get().saved_algorithms;
        let total_reviews =
            algorithms.iter().map(|algorithm| u64::from(algorithm.review_count)).sum::<u64>();
        let successful_reviews = algorithms
            .iter()
            .map(|algorithm| {
                u64::from(algorithm.hard_count)
                    + u64::from(algorithm.good_count)
                    + u64::from(algorithm.easy_count)
            })
            .sum::<u64>();
        let again_reviews =
            algorithms.iter().map(|algorithm| u64::from(algorithm.again_count)).sum::<u64>();
        let success_rate = if total_reviews == 0 {
            "—".to_string()
        } else {
            format!("{:.1}%", successful_reviews as f64 * 100.0 / total_reviews as f64)
        };
        (total_reviews, success_rate, again_reviews)
    };

    let current_practice_algorithm = move || {
        let id = practice_algorithm_id.get()?;
        preferences.get().saved_algorithms.into_iter().find(|algorithm| algorithm.id == id)
    };

    let start_due_algorithm = move |_: web_sys::MouseEvent| {
        let now = wall_clock_ms();
        let next = preferences
            .get_untracked()
            .saved_algorithms
            .into_iter()
            .filter(|algorithm| algorithm.due_at_ms <= now)
            .min_by_key(|algorithm| (algorithm.due_at_ms, algorithm.name.to_lowercase()));
        if let Some(algorithm) = next {
            set_practice_algorithm_id.set(Some(algorithm.id));
            set_practice_algorithm_revealed.set(false);
            set_status_message.set("アルゴリズム練習を開始しました".to_string());
        } else {
            set_status_message.set("復習が必要なアルゴリズムはありません".to_string());
        }
    };
    let start_random_due_algorithm = move |_: web_sys::MouseEvent| {
        let now = wall_clock_ms();
        let due = preferences
            .get_untracked()
            .saved_algorithms
            .into_iter()
            .filter(|algorithm| algorithm.due_at_ms <= now)
            .collect::<Vec<_>>();
        if due.is_empty() {
            set_status_message.set("復習が必要なアルゴリズムはありません".to_string());
            return;
        }
        let index = (js_sys::Math::random() * due.len() as f64).floor() as usize;
        if let Some(algorithm) = due.get(index.min(due.len() - 1)) {
            set_practice_algorithm_id.set(Some(algorithm.id.clone()));
            set_practice_algorithm_revealed.set(false);
            set_status_message.set("ランダム復習を開始しました".to_string());
        }
    };

    let remove_algorithm = move |algorithm_id: String| {
        let Some(window) = web_sys::window() else {
            return;
        };
        let name = preferences
            .get_untracked()
            .saved_algorithms
            .iter()
            .find(|algorithm| algorithm.id == algorithm_id)
            .map(|algorithm| algorithm.name.clone())
            .unwrap_or_else(|| "このアルゴリズム".to_string());
        if !window
            .confirm_with_message(&format!(
                "「{}」をアルゴリズムライブラリから削除しますか？",
                name
            ))
            .unwrap_or(false)
        {
            return;
        }
        update_preferences(
            preferences,
            set_preferences,
            set_preferences_storage_error,
            |current| {
                current.saved_algorithms.retain(|algorithm| algorithm.id != algorithm_id);
            },
        );
        if practice_algorithm_id.get_untracked().as_deref() == Some(algorithm_id.as_str()) {
            set_practice_algorithm_id.set(None);
            set_practice_algorithm_revealed.set(false);
        }
        if editing_algorithm_id.get_untracked().as_deref() == Some(algorithm_id.as_str()) {
            set_editing_algorithm_id.set(None);
            set_algorithm_name.set(String::new());
            set_algorithm_category.set("OLL".to_string());
            set_algorithm_puzzle_key.set("333".to_string());
            set_algorithm_text.set(String::new());
            set_algorithm_notes.set(String::new());
        }
        set_status_message.set(format!("「{}」を削除しました", name));
    };

    let review_algorithm = std::sync::Arc::new(move |grade: ReviewGrade| {
        if !practice_algorithm_revealed.get_untracked() {
            set_status_message.set("先にアルゴリズムを表示して確認してください".to_string());
            return;
        }
        let Some(algorithm_id) = practice_algorithm_id.get_untracked() else {
            set_status_message.set("練習するアルゴリズムを選択してください".to_string());
            return;
        };
        let now = wall_clock_ms();
        let mut current = preferences.get_untracked();
        let Some(card) =
            current.saved_algorithms.iter_mut().find(|algorithm| algorithm.id == algorithm_id)
        else {
            set_practice_algorithm_id.set(None);
            set_practice_algorithm_revealed.set(false);
            set_status_message.set("アルゴリズムが見つかりません".to_string());
            return;
        };
        let name = card.name.clone();
        let duration_ms = practice_started_at_ms
            .get_untracked()
            .map(|started_at| now.saturating_sub(started_at))
            .unwrap_or(0);
        training::apply_review_with_duration(card, grade, now, duration_ms);
        set_practice_started_at_ms.set(None);
        let interval_days = card.interval_days;
        let saved_algorithms = current.saved_algorithms.clone();
        update_preferences(preferences, set_preferences, set_preferences_storage_error, |stored| {
            stored.saved_algorithms = saved_algorithms;
        });

        let next_due = current
            .saved_algorithms
            .iter()
            .filter(|algorithm| algorithm.id != algorithm_id && algorithm.due_at_ms <= now)
            .min_by_key(|algorithm| (algorithm.due_at_ms, algorithm.name.to_lowercase()))
            .map(|algorithm| algorithm.id.clone());
        set_practice_algorithm_id.set(next_due);
        set_practice_algorithm_revealed.set(false);
        let due_text = if grade == ReviewGrade::Again {
            "5分後にもう一度".to_string()
        } else if interval_days == 1 {
            "明日".to_string()
        } else {
            format!("{}日後", interval_days)
        };
        set_status_message.set(format!("「{}」を記録しました。次回の復習: {}", name, due_text));
    });
    // Keep the callback in a Copy handle so nested reactive closures do not move its Arc.
    let review_algorithm_store = StoredValue::new(review_algorithm);
    let generate_batch = move |_| {
        let choice = selected_puzzle.get_untracked();
        let count = batch_count.get_untracked() as usize;
        let seed = batch_seed.get_untracked().trim().to_string();
        let set_results = set_batch_results;
        let set_status = set_status_message;
        set_status.set("スクランブルを生成中…".to_string());
        wasm_bindgen_futures::spawn_local(async move {
            let generated = crate::scramble_worker::generate_many(
                choice,
                count,
                if seed.is_empty() { None } else { Some(seed.as_str()) },
            )
            .await;
            match generated {
                Ok(results) => {
                    set_results.set(results);
                    set_status.set(if seed.is_empty() {
                        "ランダムスクランブルを生成しました".to_string()
                    } else {
                        "シード付きスクランブルを生成しました".to_string()
                    });
                }
                Err(error) => {
                    web_sys::console::error_1(&error.clone().into());
                    set_status.set(error);
                }
            }
        });
    };

    let copy_batch = move |_| {
        let text = batch_results.get_untracked().join("\n");
        copy_text(&text);
        set_status_message.set("スクランブルをコピーしました".to_string());
    };

    let download_batch = move |_| {
        let text = batch_results.get_untracked().join("\n");
        match export::download_text("sora-scrambles.txt", "text/plain;charset=utf-8", &text) {
            Ok(()) => set_status_message.set("スクランブル一覧を保存しました".to_string()),
            Err(error) => set_status_message.set(error),
        }
    };

    let copy_backup = move |_| {
        let current = preferences.get_untracked();
        match export::backup_json_with_preferences(
            &solves.get_untracked(),
            &current.sessions,
            &current.active_session_id,
            &current.active_puzzle_key,
            &current.saved_scrambles,
            &current.saved_algorithms,
            &current,
        ) {
            Ok(json) => {
                copy_text(&json);
                set_status_message.set("記録とセッションをJSON形式でコピーしました".to_string());
            }
            Err(error) => {
                web_sys::console::error_1(&error.clone().into());
                set_status_message.set(format!("バックアップの作成に失敗しました: {error}"));
            }
        }
    };

    let download_backup = move |_| {
        let current = preferences.get_untracked();
        match export::backup_json_with_preferences(
            &solves.get_untracked(),
            &current.sessions,
            &current.active_session_id,
            &current.active_puzzle_key,
            &current.saved_scrambles,
            &current.saved_algorithms,
            &current,
        ) {
            Ok(json) => match export::download_text(
                "sora-backup.json",
                "application/json;charset=utf-8",
                &json,
            ) {
                Ok(()) => set_status_message.set("JSONバックアップを保存しました".to_string()),
                Err(error) => set_status_message.set(error),
            },
            Err(error) => {
                set_status_message.set(format!("バックアップの作成に失敗しました: {error}"))
            }
        }
    };

    let handle_backup_import = move |event: Event| {
        let Some(input) =
            event.target().and_then(|target| target.dyn_into::<HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(file) = input.files().and_then(|files| files.get(0)) else {
            return;
        };
        let Ok(reader) = FileReader::new() else {
            set_status_message.set("バックアップを読み込めません".to_string());
            return;
        };
        let callback_reader = reader.clone();
        let onload = Closure::wrap(Box::new(move |_event: Event| {
            let Ok(result) = callback_reader.result() else {
                set_status_message.set("バックアップの読み込みに失敗しました".to_string());
                return;
            };
            let Some(raw) = result.as_string() else {
                set_status_message.set("バックアップの形式が正しくありません".to_string());
                return;
            };

            let (
                imported_solves,
                imported_sessions,
                active_session_id,
                active_puzzle_key,
                imported_saved_scrambles,
                imported_saved_algorithms,
                imported_preferences,
            ) = match serde_json::from_str::<BackupDocument>(&raw) {
                Ok(backup) => {
                    if !matches!(backup.version, 1 | 2) {
                        set_status_message.set("未対応のバックアップバージョンです".to_string());
                        return;
                    }
                    if backup.sessions.is_empty() || backup.sessions.len() > 50 {
                        set_status_message.set("セッション数が正しくありません".to_string());
                        return;
                    }
                    let ids: Vec<&str> =
                        backup.sessions.iter().map(|session| session.id.as_str()).collect();
                    if ids.iter().any(|id| id.is_empty())
                        || ids.iter().collect::<std::collections::HashSet<_>>().len() != ids.len()
                        || backup.sessions.iter().any(|session| session.name.trim().is_empty())
                    {
                        set_status_message.set("セッション情報が正しくありません".to_string());
                        return;
                    }
                    if !backup.sessions.iter().any(|session| session.id == backup.active_session_id)
                    {
                        set_status_message.set("選択中セッションが見つかりません".to_string());
                        return;
                    }
                    (
                        backup.solves,
                        backup.sessions,
                        backup.active_session_id,
                        backup.active_puzzle_key,
                        backup.saved_scrambles,
                        backup.saved_algorithms,
                        backup.preferences,
                    )
                }
                Err(_) => match serde_json::from_str::<Vec<Solve>>(&raw) {
                    Ok(mut legacy_solves) => {
                        let mut current = preferences.get_untracked();
                        if current.sessions.is_empty() {
                            current.sessions.push(Session {
                                id: "default".to_string(),
                                name: "メイン".to_string(),
                                created_at_ms: 0,
                            });
                        }
                        let legacy_session_id =
                            if current.sessions.iter().any(|session| session.id == "default") {
                                "default".to_string()
                            } else if current
                                .sessions
                                .iter()
                                .any(|session| session.id == current.active_session_id)
                            {
                                current.active_session_id.clone()
                            } else {
                                current.sessions[0].id.clone()
                            };
                        for solve in &mut legacy_solves {
                            solve.session_id = legacy_session_id.clone();
                        }
                        (
                            legacy_solves,
                            current.sessions,
                            legacy_session_id,
                            current.active_puzzle_key,
                            current.saved_scrambles,
                            current.saved_algorithms,
                            None,
                        )
                    }
                    Err(error) => {
                        web_sys::console::error_1(&error.to_string().into());
                        set_status_message.set("JSON形式を確認してください".to_string());
                        return;
                    }
                },
            };

            if imported_saved_scrambles.len() > 100 {
                set_status_message.set("保存スクランブルは100件まで読み込めます".to_string());
                return;
            }
            let saved_ids: std::collections::HashSet<&str> =
                imported_saved_scrambles.iter().map(|saved| saved.id.as_str()).collect();
            if saved_ids.len() != imported_saved_scrambles.len()
                || imported_saved_scrambles.iter().any(|saved| {
                    saved.id.is_empty()
                        || saved.name.trim().is_empty()
                        || !PUZZLES.iter().any(|puzzle| puzzle.key == saved.puzzle_key)
                        || scramble::validate_scramble(
                            PUZZLES
                                .iter()
                                .find(|puzzle| puzzle.key == saved.puzzle_key)
                                .copied()
                                .unwrap(),
                            &saved.algorithm,
                        )
                        .is_err()
                })
            {
                set_status_message.set("保存スクランブルのデータが正しくありません".to_string());
                return;
            }

            if imported_saved_algorithms.len() > 500 {
                set_status_message.set("アルゴリズムは500件まで読み込めます".to_string());
                return;
            }
            let algorithm_ids: std::collections::HashSet<&str> =
                imported_saved_algorithms.iter().map(|algorithm| algorithm.id.as_str()).collect();
            if algorithm_ids.len() != imported_saved_algorithms.len()
                || imported_saved_algorithms.iter().any(|algorithm| {
                    algorithm.id.is_empty()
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
                        || !PUZZLES.iter().any(|puzzle| puzzle.key == algorithm.puzzle_key)
                        || PUZZLES
                            .iter()
                            .find(|puzzle| puzzle.key == algorithm.puzzle_key)
                            .is_none_or(|puzzle| {
                                scramble::validate_scramble(*puzzle, &algorithm.algorithm).is_err()
                            })
                })
            {
                set_status_message
                    .set("アルゴリズムライブラリのデータが正しくありません".to_string());
                return;
            }

            if imported_sessions.is_empty()
                || imported_sessions.len() > 50
                || !imported_sessions.iter().any(|session| session.id == active_session_id)
            {
                set_status_message.set("セッション情報が正しくありません".to_string());
                return;
            }

            if !PUZZLES.iter().any(|puzzle| puzzle.key == active_puzzle_key) {
                set_status_message.set("選択中の種目が見つかりません".to_string());
                return;
            }

            if !crate::models::has_unique_solve_ids(&imported_solves) {
                set_status_message
                    .set("記録IDが重複しているため、バックアップを復元できません".to_string());
                return;
            }

            let known_sessions: std::collections::HashSet<&str> =
                imported_sessions.iter().map(|session| session.id.as_str()).collect();
            if imported_solves
                .iter()
                .any(|solve| !known_sessions.contains(solve.session_id.as_str()))
            {
                set_status_message.set("記録が存在しないセッションを参照しています".to_string());
                return;
            }
            if imported_solves
                .iter()
                .any(|solve| !PUZZLES.iter().any(|puzzle| puzzle.key == solve.puzzle_key))
            {
                set_status_message.set("未対応の種目を含むバックアップです".to_string());
                return;
            }
            if !crate::models::has_valid_solve_times(&imported_solves) {
                set_status_message
                    .set("0ミリ秒の記録はDNFとして保存されている必要があります".to_string());
                return;
            }
            if !crate::models::has_valid_solve_splits(&imported_solves) {
                set_status_message.set("区間タイムのデータが正しくありません".to_string());
                return;
            }

            let mut current_preferences = preferences.get_untracked();
            current_preferences.sessions = imported_sessions;
            current_preferences.active_session_id = active_session_id;
            current_preferences.active_puzzle_key = active_puzzle_key.clone();
            current_preferences.saved_scrambles = imported_saved_scrambles;
            current_preferences.saved_algorithms = imported_saved_algorithms;
            if let Some(backup_preferences) = imported_preferences {
                current_preferences.apply_backup_preferences(backup_preferences);
            }
            set_preferences.set(current_preferences.clone());
            persist_preferences(&current_preferences, set_preferences_storage_error);
            if let Some(choice) =
                PUZZLES.iter().copied().find(|puzzle| puzzle.key == active_puzzle_key)
            {
                set_selected_puzzle.set(choice);
                let set_scramble_signal = set_scramble;
                let set_history_signal = set_scramble_history;
                let set_history_index_signal = set_scramble_history_index;
                wasm_bindgen_futures::spawn_local(async move {
                    match crate::scramble_worker::generate_next(choice).await {
                        Ok(next_scramble) => {
                            set_history_signal.set(vec![next_scramble.clone()]);
                            set_history_index_signal.set(0);
                            set_scramble_signal.set(next_scramble);
                        }
                        Err(error) => set_status_message.set(format!(
                            "復元は完了しましたが、次のスクランブル生成に失敗しました: {error}"
                        )),
                    }
                });
            }
            let imported_solve_count = imported_solves.len();
            set_solves.set(imported_solves.clone());
            save_snapshot(imported_solves, set_solve_storage_error);
            set_status_message
                .set(format!("{}件の記録とセッションを復元しました", imported_solve_count));
        }) as Box<dyn FnMut(Event)>);
        reader.set_onload(Some(onload.as_ref().unchecked_ref()));
        if let Err(error) = reader.read_as_text(&file) {
            web_sys::console::error_1(&error);
            set_status_message.set("バックアップの読み込みに失敗しました".to_string());
        }
        onload.forget();
    };

    let handle_csv_import = move |event: Event| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中はCSVを読み込めません".to_string());
            return;
        }

        let Some(input) =
            event.target().and_then(|target| target.dyn_into::<HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(file) = input.files().and_then(|files| files.get(0)) else {
            return;
        };
        input.set_value("");
        if file.size() > 5.0 * 1024.0 * 1024.0 {
            set_status_message.set("CSVファイルは5MB以下にしてください".to_string());
            return;
        }
        let Ok(reader) = FileReader::new() else {
            set_status_message.set("CSVファイルを読み込めません".to_string());
            return;
        };
        let callback_reader = reader.clone();
        let onload = Closure::wrap(Box::new(move |_event: Event| {
            let Ok(result) = callback_reader.result() else {
                set_status_message.set("CSVファイルの読み込みに失敗しました".to_string());
                return;
            };
            let Some(raw) = result.as_string() else {
                set_status_message
                    .set("CSVファイルの文字コードまたは内容を確認してください".to_string());
                return;
            };
            let imported = match export::parse_csv_document(&raw) {
                Ok(document) => document,
                Err(error) => {
                    set_status_message.set(format!("CSVを読み込めません: {error}"));
                    return;
                }
            };
            if imported.solves.is_empty() {
                set_status_message.set("CSVに試技記録がありません".to_string());
                return;
            }

            let Some(choice) =
                PUZZLES.iter().copied().find(|puzzle| puzzle.key == imported.puzzle_key)
            else {
                set_status_message.set("CSV内の種目は現在対応していません".to_string());
                return;
            };

            for (index, solve) in imported.solves.iter().enumerate() {
                if !solve.scramble.trim().is_empty() {
                    if let Err(error) = scramble::validate_scramble(choice, &solve.scramble) {
                        set_status_message.set(format!(
                            "{}件目のスクランブルが正しくありません: {}",
                            index + 1,
                            error
                        ));
                        return;
                    }
                }
                if !solve.split_times_ms.is_empty()
                    && stats::phase_durations_ms(solve).len() != solve.split_times_ms.len() + 1
                {
                    set_status_message
                        .set(format!("{}件目の区間タイムが正しくありません", index + 1));
                    return;
                }
            }

            let imported_count = imported.solves.len();
            let mut current = preferences.get_untracked();
            let mut entries = solves.get_untracked();
            if current.sessions.len() >= 50 {
                set_status_message.set(
                    "セッションは最大50個です。不要なセッションを整理してから読み込んでください"
                        .to_string(),
                );
                return;
            }

            let mut session_suffix = current.sessions.len() + 1;
            let session_id = loop {
                let candidate = format!("csv-import-{}-{}", wall_clock_ms(), session_suffix);
                if !current.sessions.iter().any(|session| session.id == candidate) {
                    break candidate;
                }
                session_suffix += 1;
            };
            let original_name = imported.session_name.chars().take(32).collect::<String>();
            let session_name =
                if current.sessions.iter().any(|session| session.name == original_name) {
                    format!(
                        "{} (CSV {})",
                        original_name.chars().take(20).collect::<String>(),
                        session_suffix
                    )
                    .chars()
                    .take(32)
                    .collect::<String>()
                } else {
                    original_name
                };

            let mut existing_ids: std::collections::HashSet<u64> =
                entries.iter().map(|solve| solve.id).collect();
            let mut next_id = wall_clock_ms().saturating_mul(1_000);
            for mut solve in imported.solves {
                while existing_ids.contains(&next_id) {
                    next_id = next_id.saturating_add(1);
                }
                solve.id = next_id;
                solve.session_id = session_id.clone();
                existing_ids.insert(next_id);
                next_id = next_id.saturating_add(1);
                entries.push(solve);
            }

            let now = wall_clock_ms();
            current.sessions.push(Session {
                id: session_id.clone(),
                name: session_name.clone(),
                created_at_ms: now,
            });
            current.active_session_id = session_id;
            current.active_puzzle_key = imported.puzzle_key.clone();

            set_solves.set(entries.clone());
            save_snapshot(entries, set_solve_storage_error);
            set_preferences.set(current.clone());
            persist_preferences(&current, set_preferences_storage_error);
            set_selected_puzzle.set(choice);

            let set_scramble_signal = set_scramble;
            let set_history_signal = set_scramble_history;
            let set_history_index_signal = set_scramble_history_index;
            wasm_bindgen_futures::spawn_local(async move {
                match crate::scramble_worker::generate_next(choice).await {
                    Ok(next_scramble) => {
                        set_history_signal.set(vec![next_scramble.clone()]);
                        set_history_index_signal.set(0);
                        set_scramble_signal.set(next_scramble);
                    }
                    Err(error) => set_status_message.set(format!(
                        "読み込みは完了しましたが、次のスクランブル生成に失敗しました: {error}"
                    )),
                }
            });
            set_status_message
                .set(format!("{}件の記録を「{}」として追加しました", imported_count, session_name));
        }) as Box<dyn FnMut(Event)>);
        reader.set_onload(Some(onload.as_ref().unchecked_ref()));
        if let Err(error) = reader.read_as_text(&file) {
            web_sys::console::error_1(&error);
            set_status_message.set("CSVファイルの読み込みに失敗しました".to_string());
        }
        onload.forget();
    };

    let handle_timer_history_import = move |event: Event| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中はcsTimerの履歴を読み込めません".to_string());
            return;
        }

        let Some(input) =
            event.target().and_then(|target| target.dyn_into::<HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(file) = input.files().and_then(|files| files.get(0)) else {
            return;
        };
        input.set_value("");
        if file.size() > 10.0 * 1024.0 * 1024.0 {
            set_status_message.set("csTimerのJSONファイルは10MB以下にしてください".to_string());
            return;
        }
        let Ok(reader) = FileReader::new() else {
            set_status_message.set("csTimerのJSONファイルを読み込めません".to_string());
            return;
        };
        let callback_reader = reader.clone();
        let onload = Closure::wrap(Box::new(move |_event: Event| {
            let Ok(result) = callback_reader.result() else {
                set_status_message.set("csTimerのJSON読み込みに失敗しました".to_string());
                return;
            };
            let Some(raw) = result.as_string() else {
                set_status_message.set("csTimerのJSONファイルの内容を確認してください".to_string());
                return;
            };
            let normalized_raw = raw.trim_start_matches('\u{FEFF}').trim_start();
            let import_result = if normalized_raw.starts_with('{') {
                export::parse_cstimer_json(normalized_raw, wall_clock_ms())
            } else {
                let csv_text = normalized_raw;
                if csv_text.starts_with("Puzzle,Category,Time(millis)")
                    || csv_text.starts_with("Puzzle;Category;Time(millis)")
                {
                    export::parse_twisty_timer_csv(&raw, wall_clock_ms())
                } else {
                    Err("csTimerのJSON、またはTwisty TimerのCSVではありません".to_string())
                }
            };
            let imported = match import_result {
                Ok(document) => document,
                Err(error) => {
                    set_status_message.set(format!("タイマー履歴を読み込めません: {error}"));
                    return;
                }
            };

            for (index, solve) in imported.solves.iter().enumerate() {
                let Some(choice) =
                    PUZZLES.iter().copied().find(|puzzle| puzzle.key == solve.puzzle_key)
                else {
                    set_status_message
                        .set(format!("{}件目の種目は現在対応していません", index + 1));
                    return;
                };
                if !solve.scramble.trim().is_empty() {
                    if let Err(error) = scramble::validate_scramble(choice, &solve.scramble) {
                        set_status_message.set(format!(
                            "{}件目のスクランブルを検証できません: {}",
                            index + 1,
                            error
                        ));
                        return;
                    }
                }
            }

            let mut current = preferences.get_untracked();
            let mut entries = solves.get_untracked();
            let existing_session_names = current
                .sessions
                .iter()
                .map(|session| (session.id.as_str(), session.name.as_str()))
                .collect::<std::collections::HashMap<_, _>>();
            let mut seen = entries
                .iter()
                .map(|solve| {
                    (
                        existing_session_names
                            .get(solve.session_id.as_str())
                            .copied()
                            .unwrap_or("")
                            .to_string(),
                        solve.puzzle_key.clone(),
                        solve.timestamp_ms,
                        solve.time_ms,
                        match solve.penalty {
                            Penalty::None => 0_u8,
                            Penalty::PlusTwo => 1,
                            Penalty::Dnf => 2,
                        },
                        solve.scramble.clone(),
                        solve.comment.clone(),
                    )
                })
                .collect::<std::collections::HashSet<_>>();
            let source_session_names = imported
                .sessions
                .iter()
                .map(|session| (session.id.clone(), session.name.clone()))
                .collect::<std::collections::HashMap<_, _>>();

            let now = wall_clock_ms();
            let mut session_id_map = std::collections::HashMap::<String, String>::new();
            let mut imported_sessions = Vec::new();
            for (index, session) in imported.sessions.iter().enumerate() {
                let candidate = format!("cstimer-import-{}-{}", now, index + 1);
                let mut unique_id = candidate.clone();
                let mut suffix = index + 1;
                while current.sessions.iter().any(|existing| existing.id == unique_id)
                    || imported_sessions.iter().any(|existing: &Session| existing.id == unique_id)
                {
                    suffix += 1;
                    unique_id = format!("cstimer-import-{}-{}", now, suffix);
                }
                session_id_map.insert(session.id.clone(), unique_id.clone());
                imported_sessions.push(Session {
                    id: unique_id,
                    name: session.name.clone(),
                    created_at_ms: session.created_at_ms,
                });
            }

            let mut next_id = now.saturating_mul(1_000);
            let mut imported_solves = Vec::new();
            let mut duplicate_count = 0_usize;
            for mut solve in imported.solves {
                let duplicate_key = (
                    source_session_names.get(&solve.session_id).cloned().unwrap_or_default(),
                    solve.puzzle_key.clone(),
                    solve.timestamp_ms,
                    solve.time_ms,
                    match solve.penalty {
                        Penalty::None => 0_u8,
                        Penalty::PlusTwo => 1,
                        Penalty::Dnf => 2,
                    },
                    solve.scramble.clone(),
                    solve.comment.clone(),
                );
                if !seen.insert(duplicate_key) {
                    duplicate_count += 1;
                    continue;
                }
                let Some(session_id) = session_id_map.get(&solve.session_id) else {
                    set_status_message.set("csTimerのセッション参照が正しくありません".to_string());
                    return;
                };
                solve.session_id = session_id.clone();
                while entries.iter().any(|existing| existing.id == next_id)
                    || imported_solves.iter().any(|existing: &Solve| existing.id == next_id)
                {
                    next_id = next_id.saturating_add(1);
                }
                solve.id = next_id;
                next_id = next_id.saturating_add(1);
                imported_solves.push(solve);
            }

            if imported_solves.is_empty() {
                set_status_message.set(format!(
                    "新しい記録はありません。{}件は既に取り込み済みです",
                    duplicate_count
                ));
                return;
            }

            let imported_session_ids = imported_solves
                .iter()
                .map(|solve| solve.session_id.clone())
                .collect::<std::collections::HashSet<_>>();
            imported_sessions.retain(|session| imported_session_ids.contains(&session.id));
            if current.sessions.len().saturating_add(imported_sessions.len()) > 50 {
                set_status_message.set("セッション数が50個を超えるため読み込めません。先にセッションを整理してください".to_string());
                return;
            }
            let Some(active_imported_session) = imported_sessions.last().cloned() else {
                set_status_message.set("取り込めるセッションがありません".to_string());
                return;
            };
            let active_puzzle_key = imported_solves
                .iter()
                .rev()
                .find(|solve| solve.session_id == active_imported_session.id)
                .map(|solve| solve.puzzle_key.clone())
                .unwrap_or_else(|| "333".to_string());
            let Some(active_choice) =
                PUZZLES.iter().copied().find(|puzzle| puzzle.key == active_puzzle_key)
            else {
                set_status_message.set("取り込み後の種目を選択できません".to_string());
                return;
            };

            entries.extend(imported_solves.iter().cloned());
            current.sessions.extend(imported_sessions.iter().cloned());
            current.active_session_id = active_imported_session.id;
            current.active_puzzle_key = active_puzzle_key;
            set_solves.set(entries.clone());
            save_snapshot(entries, set_solve_storage_error);
            set_preferences.set(current.clone());
            persist_preferences(&current, set_preferences_storage_error);
            set_selected_puzzle.set(active_choice);

            let set_scramble_signal = set_scramble;
            let set_history_signal = set_scramble_history;
            let set_history_index_signal = set_scramble_history_index;
            wasm_bindgen_futures::spawn_local(async move {
                match crate::scramble_worker::generate_next(active_choice).await {
                    Ok(next_scramble) => {
                        set_history_signal.set(vec![next_scramble.clone()]);
                        set_history_index_signal.set(0);
                        set_scramble_signal.set(next_scramble);
                    }
                    Err(error) => set_status_message.set(format!(
                        "読み込みは完了しましたが、次のスクランブル生成に失敗しました: {error}"
                    )),
                }
            });

            let missing_timestamp_note = if imported.missing_timestamps > 0 {
                format!(" / 日時不明{}件は読み込み日時を使用", imported.missing_timestamps)
            } else {
                String::new()
            };
            set_status_message.set(format!(
                "csTimerから{}件・{}セッションを追加しました（重複{}件を除外）{}",
                imported_solves.len(),
                imported_sessions.len(),
                duplicate_count,
                missing_timestamp_note
            ));
        }) as Box<dyn FnMut(Event)>);
        reader.set_onload(Some(onload.as_ref().unchecked_ref()));
        if let Err(error) = reader.read_as_text(&file) {
            web_sys::console::error_1(&error);
            set_status_message.set("csTimerのJSONファイルを読み込めませんでした".to_string());
        }
        onload.forget();
    };

    let download_algorithm_csv = move |_: web_sys::MouseEvent| {
        let algorithms = preferences.get_untracked().saved_algorithms;
        if algorithms.is_empty() {
            set_status_message.set("保存するアルゴリズムがありません".to_string());
            return;
        }
        let csv = export::algorithm_csv_document(&algorithms);
        match export::download_text("sora-algorithms.csv", "text/csv;charset=utf-8", &csv) {
            Ok(()) => set_status_message
                .set(format!("{}件のアルゴリズムをCSVに保存しました", algorithms.len())),
            Err(error) => set_status_message.set(error),
        }
    };

    let handle_algorithm_csv_import = move |event: Event| {
        let Some(input) =
            event.target().and_then(|target| target.dyn_into::<HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(file) = input.files().and_then(|files| files.get(0)) else {
            return;
        };
        input.set_value("");
        if file.size() > 5.0 * 1024.0 * 1024.0 {
            set_status_message.set("アルゴリズムCSVは5MB以下にしてください".to_string());
            return;
        }
        let Ok(reader) = FileReader::new() else {
            set_status_message.set("CSVファイルを読み込めません".to_string());
            return;
        };
        let callback_reader = reader.clone();
        let onload = Closure::wrap(Box::new(move |_event: Event| {
            let Ok(result) = callback_reader.result() else {
                set_status_message.set("アルゴリズムCSVの読み込みに失敗しました".to_string());
                return;
            };
            let Some(raw) = result.as_string() else {
                set_status_message
                    .set("CSVファイルの文字コードまたは内容を確認してください".to_string());
                return;
            };
            let imported = match export::parse_algorithm_csv_document(&raw, wall_clock_ms()) {
                Ok(algorithms) => algorithms,
                Err(error) => {
                    set_status_message.set(format!("アルゴリズムCSVを読み込めません: {error}"));
                    return;
                }
            };

            let mut current = preferences.get_untracked();
            let mut used_ids = current
                .saved_algorithms
                .iter()
                .map(|algorithm| algorithm.id.clone())
                .collect::<std::collections::HashSet<_>>();
            let mut seen_cases = current
                .saved_algorithms
                .iter()
                .map(|algorithm| {
                    (
                        algorithm.name.to_lowercase(),
                        algorithm.category.clone(),
                        algorithm.puzzle_key.clone(),
                        algorithm.algorithm.clone(),
                    )
                })
                .collect::<std::collections::HashSet<_>>();
            let mut imported_count = 0_usize;
            let mut duplicate_count = 0_usize;
            let mut suffix = 0_usize;
            for mut algorithm in imported {
                let case_key = (
                    algorithm.name.to_lowercase(),
                    algorithm.category.clone(),
                    algorithm.puzzle_key.clone(),
                    algorithm.algorithm.clone(),
                );
                if !seen_cases.insert(case_key) {
                    duplicate_count += 1;
                    continue;
                }

                while used_ids.contains(&algorithm.id) {
                    algorithm.id = format!("algorithm-import-{}-{}", wall_clock_ms(), suffix);
                    suffix += 1;
                }
                used_ids.insert(algorithm.id.clone());
                current.saved_algorithms.push(algorithm);
                imported_count += 1;
            }

            if imported_count == 0 {
                set_status_message
                    .set(format!("新しいケースはありません。{}件は登録済みです", duplicate_count));
                return;
            }
            if current.saved_algorithms.len() > 500 {
                set_status_message.set(format!(
                    "登録上限500件を超えるため読み込めません（現在{}件、新規{}件）",
                    preferences.get_untracked().saved_algorithms.len(),
                    imported_count
                ));
                return;
            }

            let total = current.saved_algorithms.len();
            set_preferences.set(current.clone());
            persist_preferences(&current, set_preferences_storage_error);
            set_status_message.set(format!(
                "{}件を追加しました（重複{}件を除外 / 合計{}件）",
                imported_count, duplicate_count, total
            ));
        }) as Box<dyn FnMut(Event)>);
        reader.set_onload(Some(onload.as_ref().unchecked_ref()));
        if let Err(error) = reader.read_as_text(&file) {
            web_sys::console::error_1(&error);
            set_status_message.set("アルゴリズムCSVを読み込めませんでした".to_string());
        }
        onload.forget();
    };

    let handle_image_upload = move |event: Event| {
        let Some(input) =
            event.target().and_then(|target| target.dyn_into::<HtmlInputElement>().ok())
        else {
            return;
        };
        let Some(file) = input.files().and_then(|files| files.get(0)) else {
            return;
        };
        if file.size() > 2.0 * 1024.0 * 1024.0 {
            set_status_message.set("背景画像は2MB以下のファイルを選択してください".to_string());
            input.set_value("");
            return;
        }
        let Ok(reader) = FileReader::new() else {
            set_status_message.set("画像ファイルを読み込めません".to_string());
            return;
        };
        let callback_reader = reader.clone();
        let onload = Closure::wrap(Box::new(move |_event: Event| {
            if let Ok(result) = callback_reader.result() {
                if let Some(data_url) = result.as_string() {
                    update_preferences(
                        preferences,
                        set_preferences,
                        set_preferences_storage_error,
                        |current| {
                            current.timer_background = Some(data_url);
                        },
                    );
                    set_status_message.set("背景画像を保存しました".to_string());
                }
            }
        }) as Box<dyn FnMut(Event)>);
        reader.set_onload(Some(onload.as_ref().unchecked_ref()));
        if let Err(error) = reader.read_as_data_url(&file) {
            web_sys::console::error_1(&error);
            set_status_message.set("画像ファイルの読み込みに失敗しました".to_string());
        }
        onload.forget();
    };

    let scramble_diagram = move || {
        match scramble::draw_svg(selected_puzzle.get(), &scramble.get()) {
            Ok(svg) => view! {
                <div class="scramble-diagram" inner_html=svg></div>
            }
            .into_any(),
            Err(error) => {
                web_sys::console::error_1(&error.into());
                view! { <div class="scramble-diagram scramble-diagram-error">"盤面図を表示できません"</div> }
                    .into_any()
            }
        }
    };

    let timer_display = move || match phase.get() {
        TimerPhase::Inspection => timer::format_inspection(inspection_elapsed_ms.get()),
        TimerPhase::Armed if armed_from_inspection.get() => timer::format_inspection(inspection_elapsed_ms.get()),
        TimerPhase::Armed => "0.00".to_string(),
        TimerPhase::Stopped if pending_penalty.get() == Penalty::Dnf => "DNF".to_string(),
        _ => timer::format_time_ms(elapsed_ms.get().max(0.0) as u64),
    };

    let puzzle_solves = move || {
        let puzzle_key = selected_puzzle.get().key;
        let mut entries = solves
            .get()
            .into_iter()
            .filter(|solve| solve.puzzle_key == puzzle_key)
            .collect::<Vec<_>>();
        entries.sort_by_key(|solve| (solve.timestamp_ms, solve.id));
        entries
    };
    let selected_solves = move || {
        let puzzle_key = selected_puzzle.get().key;
        let session_id = preferences.get().active_session_id;
        let mut entries = solves
            .get()
            .into_iter()
            .filter(|solve| solve.puzzle_key == puzzle_key && solve.session_id == session_id)
            .collect::<Vec<_>>();
        entries.sort_by_key(|solve| (solve.timestamp_ms, solve.id));
        entries
    };
    let analysis_solves = move || {
        let puzzle_key = selected_puzzle.get().key;
        let active_session_id = preferences.get().active_session_id;
        let include_all_sessions = stats_scope.get() == "all";
        let mut entries = solves
            .get()
            .into_iter()
            .filter(|solve| {
                solve.puzzle_key == puzzle_key
                    && (include_all_sessions || solve.session_id == active_session_id)
            })
            .collect::<Vec<_>>();
        entries.sort_by_key(|solve| (solve.timestamp_ms, solve.id));
        entries
    };
    let filtered_solves = move || {
        let query = solve_search.get().trim().to_lowercase();
        let penalty_filter = solve_penalty_filter.get();
        let mut entries = selected_solves();
        if !query.is_empty() {
            entries.retain(|solve| {
                let time = solve_label(solve).to_lowercase();
                let date = local_datetime_label(solve.timestamp_ms).to_lowercase();
                let tps = stats::turns_per_second_hundredths(solve)
                    .map(|value| format!("tps {:.2}", value as f64 / 100.0).to_lowercase())
                    .unwrap_or_default();
                solve.scramble.to_lowercase().contains(&query)
                    || solve.comment.to_lowercase().contains(&query)
                    || time.contains(&query)
                    || date.contains(&query)
                    || tps.contains(&query)
            });
        }
        match penalty_filter.as_str() {
            "ok" => entries.retain(|solve| solve.penalty == Penalty::None),
            "plus2" => entries.retain(|solve| solve.penalty == Penalty::PlusTwo),
            "dnf" => entries.retain(|solve| solve.penalty == Penalty::Dnf),
            _ => {}
        }
        let today_day = local_day_index(wall_clock_ms());
        match solve_date_filter.get().as_str() {
            "today" => entries.retain(|solve| local_day_index(solve.timestamp_ms) == today_day),
            "7d" => entries.retain(|solve| {
                let day = local_day_index(solve.timestamp_ms);
                (today_day - 6..=today_day).contains(&day)
            }),
            "30d" => entries.retain(|solve| {
                let day = local_day_index(solve.timestamp_ms);
                (today_day - 29..=today_day).contains(&day)
            }),
            "90d" => entries.retain(|solve| {
                let day = local_day_index(solve.timestamp_ms);
                (today_day - 89..=today_day).contains(&day)
            }),
            "custom" => {
                let from = local_day_index_from_input(&solve_date_from.get());
                let to = local_day_index_from_input(&solve_date_to.get());
                if from.zip(to).is_some_and(|(start, end)| start > end) {
                    entries.clear();
                } else {
                    entries.retain(|solve| {
                        let day = local_day_index(solve.timestamp_ms);
                        from.is_none_or(|start| day >= start) && to.is_none_or(|end| day <= end)
                    });
                }
            }
            _ => {}
        }
        match solve_sort.get().as_str() {
            "oldest" => entries.sort_by_key(|solve| solve.timestamp_ms),
            "fastest" => entries.sort_by_key(|solve| solve.effective_time_ms().unwrap_or(u64::MAX)),
            "slowest" => entries.sort_by_key(|solve| {
                std::cmp::Reverse(solve.effective_time_ms().unwrap_or(u64::MAX))
            }),
            _ => entries.sort_by_key(|solve| std::cmp::Reverse(solve.timestamp_ms)),
        }
        entries
    };
    let visible_history_count = move || filtered_solves().len();
    let pagination_info = move || {
        let total = filtered_solves().len();
        let total_pages = total.div_ceil(HISTORY_PAGE_SIZE);
        let page = history_page.get().min(total_pages.saturating_sub(1));
        (page, total_pages, total)
    };
    let paginated_solves = move || {
        let entries = filtered_solves();
        let page = history_page.get().min(entries.len().saturating_sub(1) / HISTORY_PAGE_SIZE);
        let start = page * HISTORY_PAGE_SIZE;
        entries.into_iter().skip(start).take(HISTORY_PAGE_SIZE).collect::<Vec<_>>()
    };
    let previous_history_page = move |_: web_sys::MouseEvent| {
        let (page, _, _) = pagination_info();
        set_history_page.set(page.saturating_sub(1));
    };
    let next_history_page = move |_: web_sys::MouseEvent| {
        let (page, total_pages, _) = pagination_info();
        if page + 1 < total_pages {
            set_history_page.set(page + 1);
        }
    };
    let selected_solve_count = move || {
        let current = preferences.get();
        let puzzle_key = selected_puzzle.get().key;
        let selected = selected_solve_ids.get();
        solves
            .get()
            .iter()
            .filter(|solve| {
                solve.session_id == current.active_session_id
                    && solve.puzzle_key == puzzle_key
                    && selected.contains(&solve.id)
            })
            .count()
    };
    let delete_single_solve = move |solve_id: u64| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中は記録を削除できません".to_string());
            return;
        }
        if let Some(deleted) = delete_solve(solves, set_solves, set_solve_storage_error, solve_id) {
            set_last_deleted_solves.set(vec![deleted]);
            set_status_message.set("記録を削除しました。元に戻せます".to_string());
        } else {
            set_status_message.set("削除対象の記録が見つかりません".to_string());
        }
    };

    let toggle_solve_selection = move |solve_id: u64| {
        let mut selected = selected_solve_ids.get_untracked();
        if !selected.insert(solve_id) {
            selected.remove(&solve_id);
        }
        set_selected_solve_ids.set(selected);
    };
    let select_visible_solves = move |_: web_sys::MouseEvent| {
        let mut selected = selected_solve_ids.get_untracked();
        for solve in paginated_solves() {
            selected.insert(solve.id);
        }
        set_selected_solve_ids.set(selected);
        set_status_message.set("このページの記録を選択しました".to_string());
    };
    let select_all_filtered_solves = move |_: web_sys::MouseEvent| {
        let mut selected = selected_solve_ids.get_untracked();
        for solve in filtered_solves() {
            selected.insert(solve.id);
        }
        set_selected_solve_ids.set(selected);
        set_status_message.set("フィルター結果の記録をすべて選択しました".to_string());
    };
    let clear_solve_selection = move |_: web_sys::MouseEvent| {
        set_selected_solve_ids.set(std::collections::HashSet::new());
    };
    let download_selected_csv = move |_: web_sys::MouseEvent| {
        let selected = selected_solve_ids.get_untracked();
        let current = preferences.get_untracked();
        let puzzle_key = selected_puzzle.get_untracked().key;
        let entries = solves
            .get_untracked()
            .into_iter()
            .filter(|solve| {
                solve.session_id == current.active_session_id
                    && solve.puzzle_key == puzzle_key
                    && selected.contains(&solve.id)
            })
            .collect::<Vec<_>>();
        if entries.is_empty() {
            set_status_message.set("CSVに保存する記録が選択されていません".to_string());
            return;
        }
        let session_name = current
            .sessions
            .iter()
            .find(|session| session.id == current.active_session_id)
            .map(|session| session.name.as_str())
            .unwrap_or("Sora");
        let csv = export::csv_document(&entries, session_name);
        match export::download_text("sora-selected-solves.csv", "text/csv;charset=utf-8", &csv) {
            Ok(()) => {
                set_status_message.set(format!("選択した{}件をCSVに保存しました", entries.len()))
            }
            Err(error) => set_status_message.set(error),
        }
    };

    let apply_selected_penalty = std::sync::Arc::new(move |penalty: Penalty| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中はペナルティを一括変更できません".to_string());
            return;
        }

        let selected = selected_solve_ids.get_untracked();
        let current = preferences.get_untracked();
        let puzzle_key = selected_puzzle.get_untracked().key;
        let mut entries = solves.get_untracked();
        let ids_to_update = entries
            .iter()
            .filter(|solve| {
                solve.session_id == current.active_session_id
                    && solve.puzzle_key == puzzle_key
                    && selected.contains(&solve.id)
            })
            .map(|solve| solve.id)
            .collect::<std::collections::HashSet<_>>();
        if ids_to_update.is_empty() {
            set_status_message.set("変更する記録が選択されていません".to_string());
            return;
        }

        let label = match penalty {
            Penalty::None => "OK",
            Penalty::PlusTwo => "+2",
            Penalty::Dnf => "DNF",
        };
        let Some(window) = web_sys::window() else {
            return;
        };
        let confirmation = format!(
            "現在のセッションで選択した{}件を{}に変更します。続行しますか？",
            ids_to_update.len(),
            label
        );
        if !window.confirm_with_message(&confirmation).unwrap_or(false) {
            return;
        }

        for solve in &mut entries {
            if ids_to_update.contains(&solve.id) {
                solve.penalty = penalty;
            }
        }
        set_solves.set(entries.clone());
        save_snapshot(entries, set_solve_storage_error);
        set_status_message.set(format!(
            "選択した{}件を{}に変更しました",
            ids_to_update.len(),
            label
        ));
    });
    let bulk_penalty_ok = StoredValue::new(std::sync::Arc::new({
        let apply = apply_selected_penalty.clone();
        move |_: web_sys::MouseEvent| apply(Penalty::None)
    }));
    let bulk_penalty_plus_two = StoredValue::new(std::sync::Arc::new({
        let apply = apply_selected_penalty.clone();
        move |_: web_sys::MouseEvent| apply(Penalty::PlusTwo)
    }));
    let bulk_penalty_dnf = StoredValue::new(std::sync::Arc::new({
        let apply = apply_selected_penalty.clone();
        move |_: web_sys::MouseEvent| apply(Penalty::Dnf)
    }));

    let move_selected_solves = move |_: web_sys::MouseEvent| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中は記録を別セッションへ移動できません".to_string());
            return;
        }

        let selected = selected_solve_ids.get_untracked();
        let current = preferences.get_untracked();
        let puzzle_key = selected_puzzle.get_untracked().key;
        let target_id = bulk_target_session_id.get_untracked();
        if target_id.is_empty() || target_id == current.active_session_id {
            set_status_message.set("移動先のセッションを選択してください".to_string());
            return;
        }
        let Some(target_name) = current
            .sessions
            .iter()
            .find(|session| session.id == target_id)
            .map(|session| session.name.clone())
        else {
            set_status_message.set("移動先のセッションが見つかりません".to_string());
            return;
        };

        let mut entries = solves.get_untracked();
        let ids_to_move = entries
            .iter()
            .filter(|solve| {
                solve.session_id == current.active_session_id
                    && solve.puzzle_key == puzzle_key
                    && selected.contains(&solve.id)
            })
            .map(|solve| solve.id)
            .collect::<std::collections::HashSet<_>>();
        if ids_to_move.is_empty() {
            set_status_message.set("移動する記録が選択されていません".to_string());
            return;
        }

        let Some(window) = web_sys::window() else {
            return;
        };
        let confirmation = format!(
            "選択した{}件を「{}」へ移動します。タイム・スクランブル・ペナルティ・コメントは保持されます。続行しますか？",
            ids_to_move.len(), target_name
        );
        if !window.confirm_with_message(&confirmation).unwrap_or(false) {
            return;
        }

        for solve in &mut entries {
            if ids_to_move.contains(&solve.id) {
                solve.session_id = target_id.clone();
            }
        }
        let moved_count = ids_to_move.len();
        set_solves.set(entries.clone());
        save_snapshot(entries, set_solve_storage_error);
        set_selected_solve_ids.set(std::collections::HashSet::new());
        set_bulk_target_session_id.set(String::new());
        set_status_message.set(format!("{}件を「{}」へ移動しました", moved_count, target_name));
    };

    let restore_deleted_solves = move |_: web_sys::MouseEvent| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中は記録を復元できません".to_string());
            return;
        }

        let deleted = last_deleted_solves.get_untracked();
        if deleted.is_empty() {
            set_status_message.set("元に戻せる削除はありません".to_string());
            return;
        }
        let current = preferences.get_untracked();
        if deleted
            .iter()
            .any(|solve| !current.sessions.iter().any(|session| session.id == solve.session_id))
        {
            set_status_message.set("元のセッションが削除されているため復元できません".to_string());
            return;
        }

        let mut entries = solves.get_untracked();
        let mut existing_ids =
            entries.iter().map(|solve| solve.id).collect::<std::collections::HashSet<_>>();
        let mut next_id = wall_clock_ms().saturating_mul(1_000);
        let mut restored_count = 0_usize;
        for mut solve in deleted {
            if existing_ids.contains(&solve.id) {
                while existing_ids.contains(&next_id) {
                    next_id = next_id.saturating_add(1);
                }
                solve.id = next_id;
                next_id = next_id.saturating_add(1);
            }
            existing_ids.insert(solve.id);
            entries.push(solve);
            restored_count += 1;
        }
        entries.sort_by_key(|solve| (solve.timestamp_ms, solve.id));
        set_solves.set(entries.clone());
        save_snapshot(entries, set_solve_storage_error);
        set_last_deleted_solves.set(Vec::new());
        set_status_message.set(format!("{}件の記録を復元しました", restored_count));
    };

    let delete_selected_solves = move |_: web_sys::MouseEvent| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中は記録を一括削除できません".to_string());
            return;
        }

        let selected = selected_solve_ids.get_untracked();
        let current = preferences.get_untracked();
        let puzzle_key = selected_puzzle.get_untracked().key;
        let mut entries = solves.get_untracked();
        let ids_to_delete = entries
            .iter()
            .filter(|solve| {
                solve.session_id == current.active_session_id
                    && solve.puzzle_key == puzzle_key
                    && selected.contains(&solve.id)
            })
            .map(|solve| solve.id)
            .collect::<std::collections::HashSet<_>>();
        if ids_to_delete.is_empty() {
            set_selected_solve_ids.set(std::collections::HashSet::new());
            set_status_message.set("削除する記録が選択されていません".to_string());
            return;
        }

        let Some(window) = web_sys::window() else {
            return;
        };
        let confirmation = format!(
            "現在のセッションから選択した{}件の記録を削除します。この操作は元に戻せません。続行しますか？",
            ids_to_delete.len()
        );
        if !window.confirm_with_message(&confirmation).unwrap_or(false) {
            return;
        }

        let deleted_entries = entries
            .iter()
            .filter(|solve| ids_to_delete.contains(&solve.id))
            .cloned()
            .collect::<Vec<_>>();
        entries.retain(|solve| !ids_to_delete.contains(&solve.id));
        let deleted_count = deleted_entries.len();
        set_solves.set(entries.clone());
        save_snapshot(entries, set_solve_storage_error);
        set_selected_solve_ids.set(std::collections::HashSet::new());
        set_last_deleted_solves.set(deleted_entries);
        set_status_message.set(format!("{}件の記録を削除しました。元に戻せます", deleted_count));
    };

    let stats_cache = Memo::new(move |_| stats::calculate(&analysis_solves()));
    let stat = move || stats_cache.get();
    let custom_average = move || {
        let count = custom_average_count.get().parse::<usize>().unwrap_or(25).clamp(2, 1_000);
        let entries = analysis_solves();
        let start = entries.len().saturating_sub(count);
        stats::trimmed_average(&entries[start..], count)
    };
    let history_count = move || selected_solves().len();
    let analysis_history_count = move || analysis_solves().len();

    let current_session_name = move || {
        let current = preferences.get();
        current
            .sessions
            .iter()
            .find(|session| session.id == current.active_session_id)
            .map(|session| session.name.clone())
            .unwrap_or_else(|| "メイン".to_string())
    };

    let select_session = move |session_id: String| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中はセッションを変更できません".to_string());
            return;
        }
        let exists =
            preferences.get_untracked().sessions.iter().any(|session| session.id == session_id);
        if !exists {
            set_status_message.set("セッションが見つかりません".to_string());
            return;
        }
        set_selected_solve_ids.set(std::collections::HashSet::new());
        set_bulk_target_session_id.set(String::new());
        update_preferences(
            preferences,
            set_preferences,
            set_preferences_storage_error,
            |current| current.active_session_id = session_id,
        );
        set_status_message.set("セッションを切り替えました".to_string());
        set_active_page.set(Page::Timer);
    };

    let create_session = move |_| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中は新しいセッションを作成できません".to_string());
            return;
        }
        let mut current = preferences.get_untracked();
        if current.sessions.len() >= 50 {
            set_status_message.set("セッションは最大50個まで作成できます".to_string());
            return;
        }
        let typed_name = new_session_name.get_untracked().trim().to_string();
        let name = if typed_name.is_empty() {
            format!("セッション {}", current.sessions.len() + 1)
        } else {
            typed_name
        };
        let session_id = format!("session-{}-{}", wall_clock_ms(), current.sessions.len());
        current.sessions.push(Session {
            id: session_id.clone(),
            name: name.clone(),
            created_at_ms: wall_clock_ms(),
        });
        current.active_session_id = session_id;
        set_preferences.set(current.clone());
        persist_preferences(&current, set_preferences_storage_error);
        set_new_session_name.set(String::new());
        set_status_message.set(format!("{}を作成しました", name));
    };

    let merge_session = move |_| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中はセッションを統合できません".to_string());
            return;
        }

        let source_id = merge_source_session_id.get_untracked();
        let mut current = preferences.get_untracked();
        let target_id = current.active_session_id.clone();
        if source_id.is_empty() || source_id == target_id {
            set_status_message.set("統合するセッションを選択してください".to_string());
            return;
        }

        let Some(source_name) = current
            .sessions
            .iter()
            .find(|session| session.id == source_id)
            .map(|session| session.name.clone())
        else {
            set_status_message.set("統合元のセッションが見つかりません".to_string());
            return;
        };
        let target_name = current
            .sessions
            .iter()
            .find(|session| session.id == target_id)
            .map(|session| session.name.clone())
            .unwrap_or_else(|| "現在のセッション".to_string());
        let existing_count =
            solves.get_untracked().iter().filter(|solve| solve.session_id == source_id).count();

        let Some(window) = web_sys::window() else {
            return;
        };
        let confirmation = format!(
            "「{}」を「{}」に統合します。{}件の記録を移動し、統合元セッションを削除します。続行しますか？",
            source_name, target_name, existing_count
        );
        if !window.confirm_with_message(&confirmation).unwrap_or(false) {
            return;
        }

        let mut entries = solves.get_untracked();
        let mut moved_count = 0_usize;
        for solve in &mut entries {
            if solve.session_id == source_id {
                solve.session_id = target_id.clone();
                moved_count += 1;
            }
        }
        current.sessions.retain(|session| session.id != source_id);
        set_solves.set(entries.clone());
        save_snapshot(entries, set_solve_storage_error);
        set_preferences.set(current.clone());
        persist_preferences(&current, set_preferences_storage_error);
        set_merge_source_session_id.set(String::new());
        set_status_message
            .set(format!("{}件の記録を「{}」へ統合しました", moved_count, target_name));
    };

    let split_session = move |_| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中はセッションを分割できません".to_string());
            return;
        }

        let mut current = preferences.get_untracked();
        if current.sessions.len() >= 50 {
            set_status_message.set("セッションは最大50個まで作成できます".to_string());
            return;
        }
        let split_count = match split_session_count.get_untracked().trim().parse::<usize>() {
            Ok(count) if (1..=2_000).contains(&count) => count,
            _ => {
                set_status_message
                    .set("分割する件数は1〜2,000の範囲で入力してください".to_string());
                return;
            }
        };

        let source_id = current.active_session_id.clone();
        let source_name = current
            .sessions
            .iter()
            .find(|session| session.id == source_id)
            .map(|session| session.name.clone())
            .unwrap_or_else(|| "セッション".to_string());
        let typed_name = split_session_name.get_untracked().trim().to_string();
        let destination_name = if typed_name.is_empty() {
            format!("{} (分割)", source_name)
        } else {
            typed_name.chars().take(32).collect()
        };

        let mut entries = solves.get_untracked();
        let mut candidates = entries
            .iter()
            .enumerate()
            .filter(|(_, solve)| solve.session_id == source_id)
            .map(|(index, solve)| (solve.timestamp_ms, solve.id, index))
            .collect::<Vec<_>>();
        candidates.sort_by_key(|(timestamp, id, index)| (*timestamp, *id, *index));
        if candidates.len() < split_count {
            set_status_message
                .set(format!("現在のセッションには{}件しか記録がありません", candidates.len()));
            return;
        }

        let selected_indices: std::collections::HashSet<usize> =
            candidates.into_iter().rev().take(split_count).map(|(_, _, index)| index).collect();
        let Some(window) = web_sys::window() else {
            return;
        };
        let confirmation = format!(
            "「{}」から新しいセッション「{}」へ、最新の{}件を移動します。続行しますか？",
            source_name,
            destination_name,
            selected_indices.len()
        );
        if !window.confirm_with_message(&confirmation).unwrap_or(false) {
            return;
        }

        let mut suffix = current.sessions.len();
        let session_id = loop {
            let candidate = format!("session-{}-{}", wall_clock_ms(), suffix);
            if !current.sessions.iter().any(|session| session.id == candidate) {
                break candidate;
            }
            suffix += 1;
        };
        let now = wall_clock_ms();
        current.sessions.push(Session {
            id: session_id.clone(),
            name: destination_name.clone(),
            created_at_ms: now,
        });
        let mut moved_count = 0_usize;
        for (index, solve) in entries.iter_mut().enumerate() {
            if selected_indices.contains(&index) && solve.session_id == source_id {
                solve.session_id = session_id.clone();
                moved_count += 1;
            }
        }
        current.active_session_id = session_id;
        set_solves.set(entries.clone());
        save_snapshot(entries, set_solve_storage_error);
        set_preferences.set(current.clone());
        persist_preferences(&current, set_preferences_storage_error);
        set_split_session_name.set(String::new());
        set_split_session_count.set("20".to_string());
        set_status_message
            .set(format!("最新の{}件を「{}」へ移動しました", moved_count, destination_name));
    };

    let rename_session = move |_| {
        let new_name = rename_session_name.get_untracked().trim().to_string();
        if new_name.is_empty() {
            set_status_message.set("セッション名を入力してください".to_string());
            return;
        }
        let mut current = preferences.get_untracked();
        if let Some(session) =
            current.sessions.iter_mut().find(|session| session.id == current.active_session_id)
        {
            session.name = new_name.clone();
            set_preferences.set(current.clone());
            persist_preferences(&current, set_preferences_storage_error);
            set_rename_session_name.set(String::new());
            set_status_message.set(format!("セッション名を{}に変更しました", new_name));
        } else {
            set_status_message.set("セッションが見つかりません".to_string());
        }
    };

    let delete_session = move |_| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中はセッションを削除できません".to_string());
            return;
        }
        let mut current = preferences.get_untracked();
        if current.sessions.len() <= 1 {
            set_status_message.set("最後のセッションは削除できません".to_string());
            return;
        }
        let Some(window) = web_sys::window() else {
            return;
        };
        let confirmed = window
            .confirm_with_message("現在のセッションと、その中の記録を削除します。続行しますか？")
            .unwrap_or(false);
        if !confirmed {
            return;
        }
        let deleted_id = current.active_session_id.clone();
        current.sessions.retain(|session| session.id != deleted_id);
        current.active_session_id = current.sessions[0].id.clone();
        let mut entries = solves.get_untracked();
        entries.retain(|solve| solve.session_id != deleted_id);
        set_solves.set(entries.clone());
        save_snapshot(entries, set_solve_storage_error);
        set_preferences.set(current.clone());
        persist_preferences(&current, set_preferences_storage_error);
        set_status_message.set("セッションと記録を削除しました".to_string());
    };

    let start_edit_solve = move |solve_id: u64, time_ms: u64| {
        set_editing_solve_id.set(Some(solve_id));
        set_manual_time.set(timer::format_time_ms(time_ms));
        set_status_message.set("タイムを編集しています".to_string());
    };

    let cancel_edit_solve = move |_| {
        set_editing_solve_id.set(None);
        set_manual_time.set(String::new());
        set_status_message.set("タイム編集をキャンセルしました".to_string());
    };

    let add_manual_time = move |_| {
        if matches!(
            phase.get_untracked(),
            TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection
        ) {
            set_status_message.set("計測中は手動タイムを追加できません".to_string());
            return;
        }
        match timer::parse_time_ms(&manual_time.get_untracked()) {
            Ok(duration_ms) => {
                if duration_ms == 0 {
                    set_status_message.set("0秒の記録は保存できません".to_string());
                    return;
                }
                if let Some(solve_id) = editing_solve_id.get_untracked() {
                    if update_solve_time(
                        solves,
                        set_solves,
                        set_solve_storage_error,
                        solve_id,
                        duration_ms,
                    ) {
                        set_status_message.set("タイムを更新しました".to_string());
                    } else {
                        set_status_message.set("編集対象の記録が見つかりません".to_string());
                    }
                    set_editing_solve_id.set(None);
                } else {
                    let is_new_personal_best = append_solve(
                        solves,
                        set_solves,
                        set_solve_storage_error,
                        duration_ms,
                        "手動入力".to_string(),
                        selected_puzzle.get_untracked().key.to_string(),
                        preferences.get_untracked().active_session_id.clone(),
                        Penalty::None,
                        Vec::new(),
                    );
                    set_status_message.set(if is_new_personal_best {
                        "手動タイムで自己ベスト更新！".to_string()
                    } else {
                        "手動タイムを追加しました".to_string()
                    });
                }
                set_manual_time.set(String::new());
            }
            Err(error) => set_status_message.set(error),
        }
    };

    let copy_csv = move |_| {
        let entries = selected_solves();
        let csv = export::csv_document(&entries, &current_session_name());
        copy_text(&csv);
        set_status_message.set("現在の種目の記録をCSV形式でコピーしました".to_string());
    };

    let download_csv = move |_| {
        let entries = selected_solves();
        let csv = export::csv_document(&entries, &current_session_name());
        match export::download_text("sora-times.csv", "text/csv;charset=utf-8", &csv) {
            Ok(()) => set_status_message.set("CSVファイルを保存しました".to_string()),
            Err(error) => set_status_message.set(error),
        }
    };
    let best_display =
        move || stat().best_single_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string());
    let ao5_display =
        move || stat().ao5_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string());
    let ao12_display =
        move || stat().ao12_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string());
    let distribution =
        move || stats::time_distribution(&analysis_solves(), distribution_bucket_ms.get());
    let practice_activity = move || {
        stats::practice_activity(
            &analysis_solves(),
            local_day_index(wall_clock_ms()),
            local_day_index,
        )
    };
    let rolling_ao5 = move || stats::rolling_averages(&analysis_solves(), 5, 20);
    let rolling_ao12 = move || stats::rolling_averages(&analysis_solves(), 12, 20);
    let session_comparison = move || {
        let current = preferences.get();
        stats::compare_sessions(&solves.get(), &current.sessions, selected_puzzle.get().key)
    };
    let phase_statistics = move || stats::phase_statistics(&analysis_solves());
    let personal_best_progress = move || stats::personal_best_progress(&analysis_solves());
    let next_single_pb_target = move || stats::next_single_pb_target(&analysis_solves());
    let next_ao5_pb_target = move || stats::next_ao5_target(&analysis_solves());

    let mean_display =
        move || stat().mean_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string());

    let clear_solve_history = move |_: web_sys::MouseEvent| {
        let confirmed = web_sys::window()
            .and_then(|window| {
                window
                    .confirm_with_message(
                        "タイム履歴だけを削除します。設定とアルゴリズムは残ります。続行しますか？",
                    )
                    .ok()
            })
            .unwrap_or(false);
        if !confirmed {
            return;
        }
        let set_history = set_solves;
        let clear_undo_history = set_last_deleted_solves;
        let clear_selection = set_selected_solve_ids;
        let reset_history_page = set_history_page;
        let set_usage = set_storage_usage;
        let set_status = set_status_message;
        wasm_bindgen_futures::spawn_local(async move {
            match storage::clear_solves().await {
                Ok(()) => {
                    set_history.set(Vec::new());
                    clear_undo_history.set(Vec::new());
                    clear_selection.set(std::collections::HashSet::new());
                    reset_history_page.set(0);
                    set_status.set("タイム履歴を削除しました".to_string());
                    set_usage.set(storage::estimate_storage().await.unwrap_or(None));
                }
                Err(error) => set_status.set(format!("履歴の削除に失敗しました: {error}")),
            }
        });
    };

    let clear_all_local_data = move |_: web_sys::MouseEvent| {
        let confirmed = web_sys::window()
            .and_then(|window| window.confirm_with_message("履歴・設定・保存スクランブル・アルゴリズムをすべて削除します。バックアップがないデータは復元できません。続行しますか？").ok())
            .unwrap_or(false);
        if !confirmed {
            return;
        }
        let set_status = set_status_message;
        wasm_bindgen_futures::spawn_local(async move {
            match storage::clear_all_data().await {
                Ok(()) => {
                    if let Some(window) = web_sys::window() {
                        let _ = window.location().reload();
                    }
                }
                Err(error) => set_status.set(format!("全データの削除に失敗しました: {error}")),
            }
        });
    };

    let refresh_storage_usage = move |_: web_sys::MouseEvent| {
        let set_usage = set_storage_usage;
        let set_status = set_status_message;
        wasm_bindgen_futures::spawn_local(async move {
            match storage::estimate_storage().await {
                Ok(usage) => set_usage.set(usage),
                Err(error) => set_status.set(format!("保存容量を取得できません: {error}")),
            }
        });
    };

    let apply_color_preset = move |preset: &'static str| {
        update_preferences(
            preferences,
            set_preferences,
            set_preferences_storage_error,
            |current| apply_palette(current, preset),
        );
    };

    let theme_style = move || {
        let current = preferences.get();
        format!(
            "--app-bg:{};--surface:{};--text:{};--muted:{};--accent:{};--line:{};--timer:{};--scramble:{};--timer-surface:{};--button:{};--button-text:{};--selection:{};--success:{};--warning:{};--danger:{};--font-ui:'{}';--font-mono:'{}';--font-heading:'{}';--scramble-font-size:{}px",
            current.background_color,
            current.surface_color,
            current.text_color,
            current.muted_color,
            current.accent_color,
            current.border_color,
            current.timer_color,
            current.scramble_color,
            current.timer_surface_color,
            current.button_color,
            current.button_text_color,
            current.selection_color,
            current.success_color,
            current.warning_color,
            current.danger_color,
            if matches!(current.ui_font.as_str(), "Google Sans" | "Roboto Mono" | "Oswald" | "Arial" | "Helvetica" | "Verdana" | "Tahoma" | "Trebuchet MS" | "Georgia" | "Times New Roman" | "Garamond" | "Palatino Linotype" | "Courier New" | "Consolas" | "Menlo" | "Monaco" | "SF Pro Display" | "Segoe UI" | "Calibri" | "Candara" | "Bahnschrift" | "Impact" | "Century Gothic" | "Yu Gothic" | "Meiryo" | "Hiragino Kaku Gothic ProN" | "Noto Sans JP" | "Noto Serif JP" | "BIZ UDPGothic" | "MS Gothic" | "MS Mincho") { current.ui_font.as_str() } else { "Google Sans" },
            if matches!(current.timer_font.as_str(), "Google Sans" | "Roboto Mono" | "Oswald" | "Arial" | "Helvetica" | "Verdana" | "Tahoma" | "Trebuchet MS" | "Georgia" | "Times New Roman" | "Garamond" | "Palatino Linotype" | "Courier New" | "Consolas" | "Menlo" | "Monaco" | "SF Pro Display" | "Segoe UI" | "Calibri" | "Candara" | "Bahnschrift" | "Impact" | "Century Gothic" | "Yu Gothic" | "Meiryo" | "Hiragino Kaku Gothic ProN" | "Noto Sans JP" | "Noto Serif JP" | "BIZ UDPGothic" | "MS Gothic" | "MS Mincho") { current.timer_font.as_str() } else { "Roboto Mono" },
            if matches!(current.heading_font.as_str(), "Google Sans" | "Roboto Mono" | "Oswald" | "Arial" | "Helvetica" | "Verdana" | "Tahoma" | "Trebuchet MS" | "Georgia" | "Times New Roman" | "Garamond" | "Palatino Linotype" | "Courier New" | "Consolas" | "Menlo" | "Monaco" | "SF Pro Display" | "Segoe UI" | "Calibri" | "Candara" | "Bahnschrift" | "Impact" | "Century Gothic" | "Yu Gothic" | "Meiryo" | "Hiragino Kaku Gothic ProN" | "Noto Sans JP" | "Noto Serif JP" | "BIZ UDPGothic" | "MS Gothic" | "MS Mincho") { current.heading_font.as_str() } else { "Oswald" },
            current.scramble_font_size_px.clamp(12, 200)
        )
    };

    let timer_wallpaper_style = move || {
        preferences
            .get()
            .timer_background
            .map(|image| format!("background-image:linear-gradient(180deg,color-mix(in srgb,var(--app-bg) 25%,transparent),color-mix(in srgb,var(--app-bg) 58%,transparent)),url(\"{image}\")"))
            .unwrap_or_default()
    };

    let preview_style = move || {
        let window_size = web_sys::window()
            .map(|window| {
                let width =
                    window.inner_width().ok().and_then(|value| value.as_f64()).unwrap_or(16.0);
                let height =
                    window.inner_height().ok().and_then(|value| value.as_f64()).unwrap_or(9.0);
                (width / height).max(0.35).min(3.0)
            })
            .unwrap_or(16.0 / 9.0);
        let position = match preview_position.get() {
            Some((left, top)) => format!("left:{left}px;top:{top}px;right:auto;"),
            None => "right:22px;top:86px;".to_string(),
        };
        format!("aspect-ratio:{window_size:.4};{position}")
    };

    view! {
        <main
            class="app-shell"
            class:timer-page-active=move || active_page.get() == Page::Timer
            class:timer-focus=move || active_page.get() == Page::Timer && phase.get() == TimerPhase::Running
            class:compact=move || preferences.get().compact_mode
            style=theme_style
            tabindex="0"
            on:keydown=on_key_down
            on:keyup=on_key_up
            on:pointerdown=move |event: PointerEvent| {
                if active_page.get_untracked() == Page::Timer
                    && event.is_primary()
                    && event.button() == 0
                    && phase.get_untracked() == TimerPhase::Running
                {
                    stop_timer();
                }
            }
        >
            <header class="topbar">
                <div class="topbar-left">
                    <button
                        class="nav-toggle"
                        aria-label="ページメニューを開閉"
                        title="ページメニュー"
                        aria-controls="primary-navigation"
                        aria-expanded=move || sidebar_expanded.get().to_string()
                        on:click=move |_| set_sidebar_expanded.update(|expanded| *expanded = !*expanded)
                    >
                        {move || if sidebar_expanded.get() { "◧" } else { "☰" }}
                    </button>
                    <a class="brand" href="/" aria-label="sora ホーム">
                        <img class="brand-logo" src="/sora_logo_light.svg" alt="" aria-hidden="true" />
                        <span class="brand-word">"sora"</span>
                    </a>
                </div>
                <div class="topbar-center">
                    <img class="topbar-brand-logo" src="/sora_logo_light.svg" alt="sora" />
                    <span class="topbar-brand-word">"sora"</span>
                    <span class="topbar-divider" style:display=move || if active_page.get() == Page::Timer { "inline-block" } else { "none" }></span>
                    <select
                        class="topbar-puzzle-select"
                        aria-label="パズルを切り替え"
                        style:display=move || if active_page.get() == Page::Timer { "inline-flex" } else { "none" }
                        prop:value=move || selected_puzzle.get().key.to_string()
                        on:change=move |event| {
                            let key = event_target_value(&event);
                            if let Some(choice) = PUZZLES.iter().copied().find(|choice| choice.key == key) {
                                select_puzzle(choice);
                            }
                        }
                    >
                        {PUZZLES.iter().map(|choice| view! {
                            <option value=choice.key.to_string()>{choice.label}</option>
                        }).collect_view()}
                    </select>
                </div>
                <div class="topbar-status" role="status" aria-live="polite" aria-atomic="true">{move || status_message.get()}</div>
            </header>

            <section class="workspace" class:nav-expanded=move || sidebar_expanded.get()>
                <aside class="left-rail">
                    <nav id="primary-navigation" class="rail-scroll" aria-label="ページ">
                        <button
                            class:rail-active=move || active_page.get() == Page::Timer
                            on:click=move |_| navigate(Page::Timer)
                            title="Timer"
                            aria-label="Timer"
                        >
                            <span class="rail-icon"><MobileTabIcon name="timer"/></span>
                            <span class="rail-text">"Timer"</span>
                        </button>
                        <button
                            class:rail-active=move || matches!(active_page.get(), Page::Times | Page::Sessions | Page::Statistics)
                            on:click=move |_| navigate(Page::Statistics)
                            title="Status"
                            aria-label="Status"
                        >
                            <span class="rail-icon"><MobileTabIcon name="status"/></span>
                            <span class="rail-text">"Status"</span>
                        </button>
                        <button
                            class:rail-active=move || matches!(active_page.get(), Page::ScrambleInput | Page::ScrambleLibrary | Page::AlgorithmTrainer)
                            on:click=move |_| navigate(Page::AlgorithmTrainer)
                            title="Practice"
                            aria-label="Practice"
                        >
                            <span class="rail-icon"><MobileTabIcon name="practice"/></span>
                            <span class="rail-text">"Practice"</span>
                        </button>
                        <button
                            class:rail-active=move || matches!(active_page.get(), Page::ScrambleGenerator | Page::Tools)
                            on:click=move |_| navigate(Page::Tools)
                            title="Tools"
                            aria-label="Tools"
                        >
                            <span class="rail-icon"><MobileTabIcon name="tools"/></span>
                            <span class="rail-text">"Tools"</span>
                        </button>
                        <button
                            class:rail-active=move || matches!(active_page.get(), Page::Settings | Page::TimerLayout)
                            on:click=move |_| navigate(Page::Settings)
                            title="Settings"
                            aria-label="Settings"
                        >
                            <span class="rail-icon"><MobileTabIcon name="settings"/></span>
                            <span class="rail-text">"Settings"</span>
                        </button>
                    </nav>
                </aside>

                <div
                    class="main-content"
                    style=move || format!("--sora-page-slide-from:{}px;", if page_slide_direction.get() < 0 { "-36" } else { "36" })
                    on:contextmenu=move |event: MouseEvent| event.prevent_default()
                    on:pointerdown=move |event: PointerEvent| {
                        if active_page.get_untracked() != Page::Timer
                            || !event.is_primary()
                            || event.button() != 0
                            || !matches!(
                                phase.get_untracked(),
                                TimerPhase::Idle | TimerPhase::Stopped | TimerPhase::Inspection
                            )
                        {
                            return;
                        }
                        let Some(target) = event.target().and_then(|target| target.dyn_into::<Element>().ok()) else {
                            return;
                        };
                        if target.closest(".timer-stage").ok().flatten().is_some()
                            || is_interactive_element(&target)
                        {
                            return;
                        }
                        event.prevent_default();
                        if let Some(element) = event.current_target().and_then(|target| target.dyn_into::<Element>().ok()) {
                            let _ = element.set_pointer_capture(event.pointer_id());
                        }
                        set_pointer_armed_id.set(Some(event.pointer_id()));
                        set_armed_from_inspection.set(phase.get_untracked() == TimerPhase::Inspection);
                        set_armed_started_at_ms.set(browser_now());
                        set_hold_ready.set(false);
                        set_phase.set(TimerPhase::Armed);
                        set_status_message.set("400ms以上押し続けて、準備完了後に離してください".to_string());
                    }
                    on:pointerup=move |event: PointerEvent| {
                        if !event.is_primary()
                            || pointer_armed_id.get_untracked() != Some(event.pointer_id())
                        {
                            return;
                        }
                        set_pointer_armed_id.set(None);
                        if phase.get_untracked() == TimerPhase::Armed {
                            event.prevent_default();
                            release_hold();
                        }
                    }
                    on:pointercancel=move |event: PointerEvent| {
                        if pointer_armed_id.get_untracked() != Some(event.pointer_id()) {
                            return;
                        }
                        set_pointer_armed_id.set(None);
                        if phase.get_untracked() == TimerPhase::Armed {
                            set_hold_ready.set(false);
                            set_phase.set(if armed_from_inspection.get_untracked() {
                                TimerPhase::Inspection
                            } else {
                                TimerPhase::Stopped
                            });
                            set_status_message.set("待機をキャンセルしました".to_string());
                        }
                    }
                >
                    {move || match active_page.get() {
                        Page::Timer => view! {
                            <section class="timer-view">
                                <div class="timer-grid">
                                    <section
                                        class="timer-panel"
                                        on:click=move |event: web_sys::MouseEvent| event.stop_propagation()
                                        class:image-portrait=move || preferences.get().image_orientation == "portrait"
                                        class:image-landscape=move || preferences.get().image_orientation == "landscape"
                                    >
                                        <div class="timer-wallpaper" style=timer_wallpaper_style></div>
                                                                                {move || {
                                            let errors = [
                                                solve_storage_error.get(),
                                                preferences_storage_error.get(),
                                            ].into_iter().flatten().collect::<Vec<_>>();
                                            if errors.is_empty() {
                                                view! {}.into_any()
                                            } else {
                                                view! {
                                                    <small class="storage-save-error" role="status">{errors.join(" / ")}</small>
                                                }.into_any()
                                            }
                                        }}
                                        <div
                                            class="timer-stage"
                                            on:contextmenu=move |event: MouseEvent| event.prevent_default()
                                            on:pointerdown=move |event: PointerEvent| {
                                                if !event.is_primary() || event.button() != 0 {
                                                    return;
                                                }
                                                let Some(target) = event.target().and_then(|target| target.dyn_into::<Element>().ok()) else {
                                                    return;
                                                };
                                                if is_interactive_element(&target) {
                                                    return;
                                                }
                                                if phase.get_untracked() == TimerPhase::Running {
                                                    stop_timer();
                                                    return;
                                                }
                                                if phase.get_untracked() == TimerPhase::Armed {
                                                    return;
                                                }
                                                event.prevent_default();
                                                if let Some(element) = event.current_target().and_then(|target| target.dyn_into::<Element>().ok()) {
                                                    let _ = element.set_pointer_capture(event.pointer_id());
                                                }
                                                set_pointer_armed_id.set(Some(event.pointer_id()));
                                                set_armed_from_inspection.set(phase.get_untracked() == TimerPhase::Inspection);
                                                set_armed_started_at_ms.set(browser_now());
                                                set_hold_ready.set(false);
                                                set_phase.set(TimerPhase::Armed);
                                                set_status_message.set("400ms以上押し続けて、準備完了後に離してください".to_string());
                                            }
                                            on:pointerup=move |event: PointerEvent| {
                                                if !event.is_primary()
                                                    || pointer_armed_id.get_untracked() != Some(event.pointer_id())
                                                {
                                                    return;
                                                }
                                                set_pointer_armed_id.set(None);
                                                if phase.get_untracked() == TimerPhase::Armed {
                                                    event.prevent_default();
                                                    release_hold();
                                                }
                                            }
                                            on:pointercancel=move |event: PointerEvent| {
                                                if pointer_armed_id.get_untracked() != Some(event.pointer_id()) {
                                                    return;
                                                }
                                                set_pointer_armed_id.set(None);
                                                if phase.get_untracked() == TimerPhase::Armed {
                                                    set_hold_ready.set(false);
                                                    set_phase.set(if armed_from_inspection.get_untracked() {
                                                        TimerPhase::Inspection
                                                    } else {
                                                        TimerPhase::Stopped
                                                    });
                                                    set_status_message.set("待機をキャンセルしました".to_string());
                                                }
                                            }
                                        >
                                            <div class="timer-layout-item timer-layout-scramble-tools" style=move || timer_layout_style(&preferences.get(), "scramble-tools") on:pointerdown=move |event: PointerEvent| event.stop_propagation()>
                                                <div class="panel-topline">
                                            <div class="scramble-tools">
                                                <span class="scramble-index">"履歴"</span>
                                                <button class="icon-button" aria-label="前のスクランブル" title="前のスクランブル" disabled=move || scramble_history_index.get() == 0 on:click=previous_scramble>"‹"</button>
                                                <button class="icon-button" aria-label="次のスクランブル" title="次のスクランブル" disabled=move || { scramble_history_index.get() + 1 >= scramble_history.get().len() } on:click=move |_: web_sys::MouseEvent| {
                                                    if !matches!(phase.get_untracked(), TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection) {
                                                        let history = scramble_history.get_untracked();
                                                        let index = scramble_history_index.get_untracked();
                                                        if index + 1 < history.len() {
                                                            let next_index = index + 1;
                                                            if let Some(next) = history.get(next_index) {
                                                                set_scramble_history_index.set(next_index);
                                                                set_scramble.set(next.clone());
                                                                set_status_message.set("次のスクランブル".to_string());
                                                            }
                                                        }
                                                    }
                                                }>"›"</button>
                                                <button class="icon-button" aria-label="スクランブルをコピー" title="スクランブルをコピー" on:click=move |_| copy_text(&scramble.get_untracked())>"⧉"</button>
                                                <button class="icon-button" aria-label="新しいスクランブル" title="新しいスクランブル" disabled=move || matches!(phase.get(), TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection) on:click=generate_next>"↻"</button>
                                            </div>
                                        </div>
                                            </div>
                                            <div class="timer-layout-item timer-layout-scramble" style=move || timer_layout_style(&preferences.get(), "scramble")><div class="scramble-text">{scramble}</div></div>
                                            <div class="timer-layout-item timer-layout-stats" style=move || timer_layout_style(&preferences.get(), "stats")><div class="timer-side-stats" aria-label="セッション統計">
                                                <div><span>"ao5:"</span><strong>{ao5_display}</strong></div>
                                                <div><span>"ao12:"</span><strong>{ao12_display}</strong></div>
                                                <div><span>"avg:"</span><strong>{mean_display}</strong></div>
                                                <div><span>"pb:"</span><strong>{best_display}</strong></div>
                                            </div></div>
                                            <div class="timer-layout-item timer-layout-status" style=move || timer_layout_style(&preferences.get(), "status")><div class="timer-status" role="status" aria-live="polite">
                                                <span class="status-line"></span>
                                                <span>{move || if phase.get() == TimerPhase::Inspection || (phase.get() == TimerPhase::Armed && armed_from_inspection.get()) { "インスペクション".to_string() } else { status_message.get() }}</span>
                                                {move || if phase.get() == TimerPhase::Inspection || (phase.get() == TimerPhase::Armed && armed_from_inspection.get()) {
                                                    let elapsed = inspection_elapsed_ms.get();
                                                    if elapsed >= 17_000.0 {
                                                        view! { <span class="inspection-alert inspection-alert-dnf">"DNF"</span> }.into_any()
                                                    } else if elapsed >= 15_000.0 {
                                                        view! { <span class="inspection-alert inspection-alert-dnf">"+2 判定"</span> }.into_any()
                                                    } else if elapsed >= 12_000.0 {
                                                        view! { <span class="inspection-alert inspection-alert-critical">"12秒警告"</span> }.into_any()
                                                    } else if elapsed >= 8_000.0 {
                                                        view! { <span class="inspection-alert inspection-alert-warning">"8秒警告"</span> }.into_any()
                                                    } else {
                                                        view! {}.into_any()
                                                    }
                                                } else { view! {}.into_any() }}
                                            </div></div>
                                            <div class="timer-layout-item timer-layout-timer" style=move || timer_layout_style(&preferences.get(), "timer")><div
                                                class="time-readout"
                                                class:time-armed=move || phase.get() == TimerPhase::Armed
                                                class:time-hold-ready=move || phase.get() == TimerPhase::Armed && hold_ready.get()
                                                class:time-running=move || phase.get() == TimerPhase::Running
                                                class:time-inspection=move || phase.get() == TimerPhase::Inspection
                                                class:time-inspection-warning=move || { let elapsed = inspection_elapsed_ms.get(); (phase.get() == TimerPhase::Inspection || (phase.get() == TimerPhase::Armed && armed_from_inspection.get())) && (8_000.0..12_000.0).contains(&elapsed) }
                                                class:time-inspection-critical=move || { let elapsed = inspection_elapsed_ms.get(); (phase.get() == TimerPhase::Inspection || (phase.get() == TimerPhase::Armed && armed_from_inspection.get())) && (12_000.0..15_000.0).contains(&elapsed) }
                                                class:time-inspection-over=move || { let elapsed = inspection_elapsed_ms.get(); (phase.get() == TimerPhase::Inspection || (phase.get() == TimerPhase::Armed && armed_from_inspection.get())) && (15_000.0..f64::INFINITY).contains(&elapsed) }
                                            >
                                                {timer_display}
                                            </div></div>
                                            {move || {
                                                let last_solve = selected_solves().last().cloned();
                                                if let Some(last) = last_solve {
                                                    let last_solve_id = last.id;
                                                    view! {
                                                        <div class="timer-layout-item timer-layout-penalty" style=move || timer_layout_style(&preferences.get(), "penalty")><div class="timer-penalty-actions" on:pointerdown=move |event: PointerEvent| event.stop_propagation()>
                                                            <button on:click=move |_| update_solve_penalty(solves, set_solves, set_solve_storage_error, last_solve_id, Penalty::None)>"OK"</button>
                                                            <button on:click=move |_| update_solve_penalty(solves, set_solves, set_solve_storage_error, last_solve_id, Penalty::PlusTwo)>"+2"</button>
                                                            <button on:click=move |_| update_solve_penalty(solves, set_solves, set_solve_storage_error, last_solve_id, Penalty::Dnf)>"DNF"</button>
                                                        </div></div>
                                                    }.into_any()
                                                } else {
                                                    view! {}.into_any()
                                                }
                                            }}
                                            <div class="timer-layout-item timer-layout-diagram" style=move || timer_layout_style(&preferences.get(), "diagram")><div class="timer-scramble-diagram">{scramble_diagram}</div></div>
                                            {move || {
                                                if !preferences.get().metronome_vibration_enabled {
                                                    view! {}.into_any()
                                                } else {
                                                    view! {
                                                        <div class="timer-layout-item timer-layout-metronome" style=move || timer_layout_style(&preferences.get(), "metronome")><div class="metronome-indicator" aria-label="メトロノームの拍">
                                                            <div class="metronome-beats">
                                                                <span class:active=move || metronome_beat.get() == 0></span>
                                                                <span class:active=move || metronome_beat.get() == 1></span>
                                                                <span class:active=move || metronome_beat.get() == 2></span>
                                                                <span class:active=move || metronome_beat.get() == 3></span>
                                                            </div>
                                                            <small>{move || format!("{} BPM", preferences.get().metronome_bpm)}</small>
                                                        </div></div>
                                                    }.into_any()
                                                }
                                            }}
                                            {move || {
                                                let mut previous = 0_u64;
                                                let labels = phase_splits_ms.get().iter().enumerate().map(|(index, split)| {
                                                    let duration = split.saturating_sub(previous);
                                                    previous = *split;
                                                    format!("{}: {}", index + 1, timer::format_time_ms(duration))
                                                }).collect::<Vec<_>>();
                                                if labels.is_empty() {
                                                    view! {}.into_any()
                                                } else {
                                                    view! { <div class="timer-layout-item timer-layout-splits" style=move || timer_layout_style(&preferences.get(), "splits")><div class="phase-split-readout">{labels.join(" / ")}</div></div> }.into_any()
                                                }
                                            }}
                                            <div class="timer-layout-item timer-layout-controls" style=move || timer_layout_style(&preferences.get(), "controls")><div class="timer-controls">
                                                {move || if phase.get() == TimerPhase::Running {
                                                    view! {
                                                        <button
                                                            class="secondary-button phase-split-button"
                                                            aria-label="区間を記録"
                                                            on:click=move |_: web_sys::MouseEvent| {
                                                                match record_phase_split(phase, started_at, phase_splits_ms, set_phase_splits_ms) {
                                                                    Ok(count) => set_status_message.set(format!("第{}区間を記録しました", count)),
                                                                    Err(message) => set_status_message.set(message.to_string()),
                                                                }
                                                            }
                                                        >"区間を記録 (Ctrl + Enter)"</button>
                                                    }.into_any()
                                                } else {
                                                    view! {}.into_any()
                                                }}
                                            </div></div>
                                        </div>
                                    </section>

                                </div>
                            </section>
                        }.into_any(),

                        Page::ScrambleInput => view! {
                            <section class="content-page custom-scramble-page">
                                <div class="page-heading">
                                    <div>
                                        <div class="eyebrow">"練習 / カスタム入力"</div>
                                        <h1>"スクランブル入力"</h1>
                                        <p>"自分で用意したスクランブルをRustのTNoodleパーサーで検証してタイマーに適用します。"</p>
                                    </div>
                                    <span class="session-pill">{move || selected_puzzle.get().label}</span>
                                </div>
                                <section class="panel custom-scramble-card">
                                    <div class="settings-card-heading">
                                        <div class="settings-symbol">"⌁"</div>
                                        <div>
                                            <h2>"カスタムスクランブル"</h2>
                                            <p>"現在選択中の種目に対応する記法を入力してください。"</p>
                                        </div>
                                    </div>
                                    <textarea
                                        class="custom-scramble-textarea"
                                        rows="7"
                                        maxlength="4096"
                                        spellcheck="false"
                                        placeholder="R U R' U' F2 D2 ..."
                                        prop:value=move || custom_scramble_input.get()
                                        on:input=move |event| set_custom_scramble_input.set(event_target_value(&event))
                                    ></textarea>
                                    <div class="saved-scramble-form">
                                        <input
                                            class="session-name-input"
                                            type="text"
                                            maxlength="40"
                                            placeholder="保存名（省略可）"
                                            prop:value=move || saved_scramble_name.get()
                                            on:input=move |event| set_saved_scramble_name.set(event_target_value(&event))
                                        />
                                        <button
                                            class="secondary-button"
                                            disabled=move || {
                                                custom_scramble_input.get().trim().is_empty()
                                                    || preferences.get().saved_scrambles.len() >= 100
                                            }
                                            on:click=save_custom_scramble
                                        >"ライブラリに保存"</button>
                                    </div>
                                    <div class="custom-scramble-footer">
                                        <small>{move || format!("{} / 4,096文字", custom_scramble_input.get().chars().count())}</small>
                                        <div>
                                            <button class="secondary-button" disabled=move || custom_scramble_input.get().is_empty() on:click=move |_| set_custom_scramble_input.set(String::new())>"クリア"</button>
                                            <button
                                                class="primary-button"
                                                disabled=move || custom_scramble_input.get().trim().is_empty() || matches!(phase.get(), TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection)
                                                on:click=apply_custom_scramble
                                            >"検証してタイマーに適用"</button>
                                        </div>
                                    </div>
                                </section>
                                <section class="panel custom-scramble-note">
                                    <strong>"入力内容について"</strong>
                                    <p>"有効な手順だけが適用されます。対応しない記号や種目に存在しない手順が含まれている場合は、エラーを表示して現在のスクランブルを維持します。"</p>
                                    <p>"適用したスクランブルは直近100件のスクランブル履歴に入り、タイム記録にもそのまま保存されます。"</p>
                                </section>
                            </section>
                        }.into_any(),

                        Page::ScrambleLibrary => view! {
                            <section class="content-page scramble-library-page">
                                <div class="page-heading">
                                    <div>
                                        <div class="eyebrow">"練習 / 保存データ"</div>
                                        <h1>"スクランブルライブラリ"</h1>
                                        <p>"よく使うスクランブルを種目と名前付きで保存します。"</p>
                                    </div>
                                    <span class="session-pill">{move || preferences.get().saved_scrambles.len()}" / 100 件"</span>
                                </div>
                                <div class="scramble-library-list">
                                    {move || {
                                        let saved_items = preferences.get().saved_scrambles;
                                        if saved_items.is_empty() {
                                            view! {
                                                <section class="panel library-empty">
                                                    <div class="settings-symbol">"☆"</div>
                                                    <strong>"保存されたスクランブルはありません"</strong>
                                                    <p>"スクランブル入力ページで検証した手順を名前付きで保存できます。"</p>
                                                    <button class="secondary-button" on:click=move |_| navigate(Page::ScrambleInput)>"スクランブルを入力"</button>
                                                </section>
                                            }.into_any()
                                        } else {
                                            saved_items.into_iter().rev().map(|saved| {
                                                let saved_for_apply = saved.clone();
                                                let saved_id = saved.id.clone();
                                                let puzzle_name = PUZZLES.iter()
                                                    .find(|choice| choice.key == saved.puzzle_key)
                                                    .map(|choice| choice.label)
                                                    .unwrap_or("不明な種目");
                                                view! {
                                                    <article class="panel saved-scramble-card">
                                                        <div class="saved-scramble-heading">
                                                            <div>
                                                                <strong>{saved.name.clone()}</strong>
                                                                <span class="session-pill">{puzzle_name}</span>
                                                            </div>
                                                            <div class="saved-scramble-actions">
                                                                <button class="primary-button" on:click=move |_| apply_saved_scramble(saved_for_apply.clone())>"適用"</button>
                                                                <button class="secondary-button danger-button" on:click=move |_| delete_saved_scramble(saved_id.clone())>"削除"</button>
                                                            </div>
                                                        </div>
                                                        <code>{saved.algorithm.clone()}</code>
                                                        <small>{format!("保存日時: {}", js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(saved.created_at_ms as f64)).to_iso_string().as_string().unwrap_or_default())}</small>
                                                    </article>
                                                }
                                            }).collect_view().into_any()
                                        }
                                    }}
                                </div>
                            </section>
                        }.into_any(),

                        Page::AlgorithmTrainer => view! {
                            <section class="content-page algorithm-trainer-page">
                                <div class="page-heading">
                                    <div>
                                        <div class="eyebrow">"練習 / 記憶定着"</div>
                                        <h1>"アルゴリズム練習"</h1>
                                        <p>"OLL・PLL・F2Lなどのケースを登録し、復習間隔を調整しながら練習します。"</p>
                                    </div>
                                    <div class="algorithm-summary">
                                        <span class="session-pill">{move || preferences.get().saved_algorithms.len()}" / 500 ケース"</span>
                                        <span class="session-pill">{due_algorithm_count}" 復習待ち"</span>
                                        <span class="session-pill">{move || algorithm_review_summary().0}" 回レビュー"</span>
                                        <span class="session-pill">{move || algorithm_review_summary().1}" 成功率"</span>
                                        <span class="session-pill">{move || algorithm_review_summary().2}" Again"</span>
                                        <span class="session-pill">{move || format!("Lv. {}", algorithm_training_progress().level)}</span>
                                        <span class="session-pill">{move || format!("{} XP", algorithm_training_progress().experience)}</span>
                                        <button class="secondary-button" on:click=move |_| navigate(Page::ScrambleLibrary)>"スクランブルライブラリ"</button>
                                    </div>
                                    <div class="algorithm-xp-progress">
                                        <div><strong>{move || format!("レベル {} · 次のレベルまで {} XP", algorithm_training_progress().level, 100 - algorithm_training_progress().level_progress)}</strong><small>{move || format!("習得済み {} ケース · 最高連続成功 {} 回", algorithm_training_progress().mastered_algorithms, algorithm_training_progress().current_streak)}</small></div>
                                        <div class="algorithm-xp-track"><i style=move || format!("width:{}%", algorithm_training_progress().level_progress)></i></div>
                                    </div>
                                </div>

                                <div class="algorithm-trainer-grid">
                                    <section class="panel algorithm-form-card">
                                        <div class="side-heading">
                                            <span>{move || if editing_algorithm_id.get().is_some() { "アルゴリズムを編集".to_string() } else { "アルゴリズムを登録".to_string() }}</span>
                                            <span class="muted-count">"最大500件"</span>
                                        </div>
                                        <label class="algorithm-field">
                                            <span>"ケース名"</span>
                                            <input
                                                class="session-name-input"
                                                type="text"
                                                maxlength="48"
                                                placeholder="例: Sune / T-Perm"
                                                prop:value=move || algorithm_name.get()
                                                on:input=move |event| set_algorithm_name.set(event_target_value(&event))
                                            />
                                        </label>
                                        <div class="algorithm-form-row">
                                            <label class="algorithm-field">
                                                <span>"カテゴリ"</span>
                                                <select
                                                    class="select-input"
                                                    prop:value=move || algorithm_category.get()
                                                    on:change=move |event| set_algorithm_category.set(event_target_value(&event))
                                                >
                                                    <option value="OLL">"OLL"</option>
                                                    <option value="PLL">"PLL"</option>
                                                    <option value="F2L">"F2L"</option>
                                                    <option value="ZBLL">"ZBLL"</option>
                                                    <option value="CLL">"CLL"</option>
                                                    <option value="Other">"その他"</option>
                                                </select>
                                            </label>
                                            <label class="algorithm-field">
                                                <span>"種目"</span>
                                                <select
                                                    class="select-input"
                                                    prop:value=move || algorithm_puzzle_key.get()
                                                    on:change=move |event| set_algorithm_puzzle_key.set(event_target_value(&event))
                                                >
                                                    {PUZZLES.iter().map(|puzzle| {
                                                        view! { <option value=puzzle.key>{puzzle.label}</option> }
                                                    }).collect_view()}
                                                </select>
                                            </label>
                                        </div>
                                        <label class="algorithm-field">
                                            <span>"手順"</span>
                                            <textarea
                                                class="algorithm-textarea"
                                                rows="3"
                                                placeholder="R U R' U R U2 R'"
                                                prop:value=move || algorithm_text.get()
                                                on:input=move |event| set_algorithm_text.set(event_target_value(&event))
                                            ></textarea>
                                        </label>
                                        <label class="algorithm-field">
                                            <span>"メモ（任意）"</span>
                                            <textarea
                                                class="algorithm-notes-input"
                                                rows="2"
                                                maxlength="500"
                                                placeholder="持ち方・向き・意識するポイントなど"
                                                prop:value=move || algorithm_notes.get()
                                                on:input=move |event| set_algorithm_notes.set(event_target_value(&event))
                                            ></textarea>
                                        </label>
                                        <div class="algorithm-form-actions">
                                            <button
                                                class="primary-button"
                                                disabled=move || algorithm_name.get().trim().is_empty() || algorithm_text.get().trim().is_empty() || (editing_algorithm_id.get().is_none() && preferences.get().saved_algorithms.len() >= 500)
                                                on:click=save_algorithm
                                            >{move || if editing_algorithm_id.get().is_some() { "変更を保存".to_string() } else { "アルゴリズムを保存".to_string() }}</button>
                                            {move || if editing_algorithm_id.get().is_some() {
                                                view! { <button class="secondary-button" on:click=cancel_algorithm_edit>"編集をキャンセル"</button> }.into_any()
                                            } else {
                                                view! {}.into_any()
                                            }}
                                        </div>
                                        <small class="algorithm-hint">"手順は現在の種目の記法として検証してから保存します。"</small>
                                    </section>

                                    <section class="panel algorithm-practice-card">
                                        <div class="side-heading"><span>"反復練習"</span><span class="muted-count">"間隔反復"</span></div>
                                        {move || {
                                            if let Some(algorithm) = current_practice_algorithm() {
                                                let algorithm_name = algorithm.name.clone();
                                                let category = algorithm.category.clone();
                                                let puzzle_label = PUZZLES.iter()
                                                    .find(|puzzle| puzzle.key == algorithm.puzzle_key)
                                                    .map(|puzzle| puzzle.label)
                                                    .unwrap_or("不明な種目");
                                                let notes = algorithm.notes.clone();
                                                let formula = algorithm.algorithm.clone();
                                                let repetitions = algorithm.repetitions;
                                                let interval_days = algorithm.interval_days;
                                                let practice_attempts = algorithm.practice_attempts;
                                                let practice_best = algorithm.practice_best_time_ms
                                                    .map(timer::format_time_ms)
                                                    .unwrap_or_else(|| "—".to_string());
                                                let next_streak_milestone = [5_u32, 10, 25, 50].into_iter()
                                                    .find(|milestone| *milestone > repetitions);
                                                let is_mastered = repetitions >= 5;
                                                let review_algorithm = review_algorithm_store.get_value();
                                                let review_again_handler = {
                                                    let review = std::sync::Arc::clone(&review_algorithm);
                                                    move |_: web_sys::MouseEvent| review(ReviewGrade::Again)
                                                };
                                                let review_hard_handler = {
                                                    let review = std::sync::Arc::clone(&review_algorithm);
                                                    move |_: web_sys::MouseEvent| review(ReviewGrade::Hard)
                                                };
                                                let review_good_handler = {
                                                    let review = std::sync::Arc::clone(&review_algorithm);
                                                    move |_: web_sys::MouseEvent| review(ReviewGrade::Good)
                                                };
                                                let review_easy_handler = {
                                                    let review = std::sync::Arc::clone(&review_algorithm);
                                                    move |_: web_sys::MouseEvent| review(ReviewGrade::Easy)
                                                };
                                                view! {
                                                    <div class="practice-card-heading">
                                                        <span class="session-pill">{category}</span>
                                                        {if is_mastered {
                                                            view! { <span class="algorithm-mastered-badge">"習得認定"</span> }.into_any()
                                                        } else {
                                                            view! {}.into_any()
                                                        }}
                                                        <strong>{algorithm_name}</strong>
                                                        <small>{puzzle_label}" · 連続成功 "{repetitions}" 回"</small>
                                                    </div>
                                                    <div class="practice-prompt">
                                                        <span>"このケースの手順を思い出してください"</span>
                                                        {move || if practice_algorithm_revealed.get() {
                                                            let formula_to_copy = formula.clone();
                                                            view! {
                                                                <div class="practice-answer">
                                                                    <code class="practice-algorithm">{formula.clone()}</code>
                                                                    <button class="secondary-button copy-algorithm-button" on:click=move |_| copy_text(&formula_to_copy)>"手順をコピー"</button>
                                                                </div>
                                                            }.into_any()
                                                        } else {
                                                            view! {
                                                                <button class="primary-button reveal-algorithm-button" on:click=move |_| {
                                                                    set_practice_started_at_ms.set(Some(wall_clock_ms()));
                                                                    set_practice_algorithm_revealed.set(true);
                                                                }>"答えを表示"</button>
                                                            }.into_any()
                                                        }}
                                                        {if notes.is_empty() {
                                                            view! {}.into_any()
                                                        } else {
                                                            view! { <p class="practice-notes">{notes.clone()}</p> }.into_any()
                                                        }}
                                                    </div>
                                                    <div class="practice-review-footer">
                                                        <small>{format!("復習間隔: {}日 · 練習 {}回 · ベスト {}", interval_days, practice_attempts, practice_best)}</small>
                                                        <small>{match next_streak_milestone {
                                                            Some(milestone) => format!("次の習得マイルストーンまであと {} 回", milestone.saturating_sub(repetitions)),
                                                            None => "連続成功マイルストーンをすべて達成しました".to_string(),
                                                        }}</small>
                                                        <div class="practice-grade-actions">
                                                            <button class="practice-grade-button grade-again" disabled=move || !practice_algorithm_revealed.get() on:click=review_again_handler>"もう一度 +2 XP"</button>
                                                            <button class="practice-grade-button grade-hard" disabled=move || !practice_algorithm_revealed.get() on:click=review_hard_handler>"難しい +8 XP"</button>
                                                            <button class="practice-grade-button grade-good" disabled=move || !practice_algorithm_revealed.get() on:click=review_good_handler>"できた +15 XP"</button>
                                                            <button class="practice-grade-button grade-easy" disabled=move || !practice_algorithm_revealed.get() on:click=review_easy_handler>"簡単 +20 XP"</button>
                                                        </div>
                                                    </div>
                                                }.into_any()
                                            } else {
                                                let total = preferences.get().saved_algorithms.len();
                                                let due = due_algorithm_count();
                                                view! {
                                                    <div class="algorithm-practice-empty">
                                                        <div class="practice-empty-icon">"▤"</div>
                                                        <strong>{if total == 0 { "練習ケースがありません".to_string() } else if due == 0 { "復習待ちはありません".to_string() } else { "次のケースを準備できます".to_string() }}</strong>
                                                        <p>{if total == 0 { "左側のフォームから、覚えたいアルゴリズムを登録してください。".to_string() } else if due == 0 { "登録したケースはすべて復習予定に入っています。".to_string() } else { format!("{}件のケースが復習予定です。", due) }}</p>
                                                        <div class="algorithm-practice-start-actions">
                                                            <button class="primary-button" disabled=due == 0 on:click=start_due_algorithm>"期限順で復習"</button>
                                                            <button class="secondary-button" disabled=due == 0 on:click=start_random_due_algorithm>"ランダムに復習"</button>
                                                        </div>
                                                    </div>
                                                }.into_any()
                                            }
                                        }}
                                    </section>
                                </div>

                                <section class="panel algorithm-library-panel">
                                    <div class="algorithm-library-heading">
                                        <div class="algorithm-library-heading-top">
                                            <div class="side-heading"><span>"アルゴリズムライブラリ"</span><span class="muted-count">{move || filtered_algorithms().len()}" 件"</span></div>
                                            <button class="secondary-button algorithm-answer-toggle" on:click=move |_| set_show_algorithm_library_answers.set(!show_algorithm_library_answers.get_untracked())>
                                                {move || if show_algorithm_library_answers.get() { "手順を隠す".to_string() } else { "手順を表示".to_string() }}
                                            </button>
                                        </div>
                                        <div class="algorithm-library-transfer">
                                        <button class="secondary-button" disabled=move || preferences.get().saved_algorithms.is_empty() on:click=download_algorithm_csv>"CSVを書き出す"</button>
                                        <label class="algorithm-csv-import">
                                            <span>"CSVを読み込む"</span>
                                            <input type="file" accept=".csv,text/csv" aria-label="アルゴリズムCSVを読み込む" on:change=handle_algorithm_csv_import />
                                        </label>
                                    </div>
                                    <div class="algorithm-library-filters">
                                            <input
                                                class="session-name-input"
                                                type="search"
                                                placeholder="ケース名・手順・メモを検索"
                                                prop:value=move || algorithm_search.get()
                                                on:input=move |event| set_algorithm_search.set(event_target_value(&event))
                                            />
                                            <select
                                                class="select-input"
                                                prop:value=move || algorithm_category_filter.get()
                                                on:change=move |event| set_algorithm_category_filter.set(event_target_value(&event))
                                            >
                                                <option value="all">"全カテゴリ"</option>
                                                <option value="OLL">"OLL"</option>
                                                <option value="PLL">"PLL"</option>
                                                <option value="F2L">"F2L"</option>
                                                <option value="ZBLL">"ZBLL"</option>
                                                <option value="CLL">"CLL"</option>
                                                <option value="Other">"その他"</option>
                                            </select>
                                            <select
                                                class="select-input algorithm-due-filter"
                                                aria-label="復習状態で絞り込み"
                                                prop:value=move || algorithm_due_filter.get()
                                                on:change=move |event| set_algorithm_due_filter.set(event_target_value(&event))
                                            >
                                                <option value="all">"全状態"</option>
                                                <option value="due">"復習待ち"</option>
                                                <option value="scheduled">"予定あり"</option>
                                            </select>
                                        </div>
                                    </div>
                                    {move || {
                                        let items = filtered_algorithms();
                                        if items.is_empty() {
                                            view! {
                                                <div class="empty-state">
                                                    <strong>"アルゴリズムが見つかりません"</strong>
                                                    <span>"検索条件を変えるか、新しいケースを登録してください。"</span>
                                                </div>
                                            }.into_any()
                                        } else {
                                            items.into_iter().map(|algorithm| {
                                                let algorithm_id = algorithm.id.clone();
                                                let practice_id = algorithm.id.clone();
                                                let algorithm_name = algorithm.name.clone();
                                                let category = algorithm.category.clone();
                                                let formula = algorithm.algorithm.clone();
                                                let notes = algorithm.notes.clone();
                                                let interval = algorithm.interval_days;
                                                let success_rate = if algorithm.review_count == 0 {
                                                    None
                                                } else {
                                                    Some(
                                                        ((u64::from(algorithm.review_count.saturating_sub(algorithm.again_count)) * 1_000)
                                                            / u64::from(algorithm.review_count)) as u16
                                                    )
                                                };
                                                let last_practiced = algorithm.last_practiced_at_ms
                                                    .map(local_datetime_label)
                                                    .unwrap_or_else(|| "未練習".to_string());
                                                let due = algorithm.due_at_ms <= clock_timestamp_ms.get();
                                                let due_text = if due {
                                                    "復習待ち".to_string()
                                                } else {
                                                    format!("次回: {}", local_datetime_label(algorithm.due_at_ms))
                                                };
                                                view! {
                                                    <article class="algorithm-library-item">
                                                        <div class="algorithm-library-item-main">
                                                            <div class="algorithm-library-item-title">
                                                                <strong>{algorithm_name.clone()}</strong>
                                                                <span class="session-pill">{category}</span>
                                                                <span class:algorithm-due=due class="algorithm-due-label">{due_text}</span>
                                                            </div>
                                                            {move || if show_algorithm_library_answers.get() {
                                                                view! { <code>{formula.clone()}</code> }.into_any()
                                                            } else {
                                                                view! {}.into_any()
                                                            }}
                                                            {if notes.is_empty() { view! {}.into_any() } else { view! { <small>{notes}</small> }.into_any() }}
                                                            <small>{format!("レビュー {} 回 · Again {} / Hard {} / Good {} / Easy {}", algorithm.review_count, algorithm.again_count, algorithm.hard_count, algorithm.good_count, algorithm.easy_count)}</small>
                                                            <small>{format!("連続成功 {} 回 · 間隔 {} 日 · 最終練習: {}", algorithm.repetitions, interval, last_practiced)}</small>
                                                            {if let Some(rate) = success_rate {
                                                                view! {
                                                                    <div class="algorithm-success-meter">
                                                                        <span>{format!("成功率 {:.1}%", rate as f64 / 10.0)}</span>
                                                                        <div><i style=format!("width:{:.1}%", rate as f64 / 10.0)></i></div>
                                                                    </div>
                                                                }.into_any()
                                                            } else {
                                                                view! {}.into_any()
                                                            }}
                                                        </div>
                                                        <div class="algorithm-library-item-actions">
                                                            <button class="secondary-button" on:click=move |_| {
                                                                set_practice_algorithm_id.set(Some(practice_id.clone()));
                                                                set_practice_algorithm_revealed.set(false);
                                                            }>"このケースを練習"</button>
                                                            {
                                                                let edit_algorithm_id = algorithm_id.clone();
                                                                let remove_algorithm_id = algorithm_id.clone();
                                                                view! {
                                                                    <button class="secondary-button" on:click=move |_| edit_algorithm(edit_algorithm_id.clone())>"編集"</button>
                                                                    <button class="secondary-button danger-button" on:click=move |_| remove_algorithm(remove_algorithm_id.clone())>"削除"</button>
                                                                }
                                                            }
                                                        </div>
                                                    </article>
                                                }
                                            }).collect_view().into_any()
                                        }
                                    }}
                                </section>
                            </section>
                        }.into_any(),

                        Page::Times => view! {
                            <section class="content-page">
                                <div class="page-heading">
                                    <div><div class="eyebrow">"セッション / 記録"</div><h1>"タイム詳細"</h1><p>"個々の結果とスクランブルを確認・編集できます。"</p></div>
                                    <div class="times-toolbar"><span class="session-pill">{visible_history_count}" 件"</span><button class="secondary-button" on:click=download_csv>"CSVを保存"</button><button class="secondary-button" on:click=copy_csv>"CSVをコピー"</button></div>
                                </div>
                                <div class="panel manual-entry-panel">
                                    <div class="manual-entry-copy">
                                        <strong>{move || if editing_solve_id.get().is_some() { "タイムを編集".to_string() } else { "手動でタイムを追加".to_string() }}</strong>
                                        <small>"秒・分:秒・時:分:秒に対応"</small>
                                    </div>
                                    <input
                                        class="session-name-input manual-time-input"
                                        type="text"
                                        inputmode="decimal"
                                        autocomplete="off"
                                        placeholder="12.34 または 1:23.45"
                                        prop:value=move || manual_time.get()
                                        on:input=move |event| set_manual_time.set(event_target_value(&event))
                                    />
                                    <button
                                        class="primary-button"
                                        disabled=move || manual_time.get().trim().is_empty() || matches!(phase.get(), TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection)
                                        on:click=add_manual_time
                                    >{move || if editing_solve_id.get().is_some() { "更新".to_string() } else { "追加".to_string() }}</button>
                                    {move || if editing_solve_id.get().is_some() { view! { <button class="secondary-button" on:click=cancel_edit_solve>"キャンセル"</button> }.into_any() } else { view! {}.into_any() }}
                                </div>
                                <div class="panel times-filter-panel">
                                    <input
                                        class="session-name-input"
                                        type="search"
                                        placeholder="タイム・日時・TPS・スクランブル・コメントを検索"
                                        aria-label="記録を検索"
                                        prop:value=move || solve_search.get()
                                        on:input=move |event| {
                                            set_solve_search.set(event_target_value(&event));
                                            set_history_page.set(0);
                                        }
                                    />
                                    <select
                                        class="select-input times-sort-select"
                                        aria-label="記録の並べ替え"
                                        prop:value=move || solve_sort.get()
                                        on:change=move |event| {
                                            set_solve_sort.set(event_target_value(&event));
                                            set_history_page.set(0);
                                        }
                                    >
                                        <option value="newest">"新しい順"</option>
                                        <option value="oldest">"古い順"</option>
                                        <option value="fastest">"速い順"</option>
                                        <option value="slowest">"遅い順"</option>
                                    </select>
                                    <select
                                        class="select-input times-penalty-select"
                                        aria-label="ペナルティで絞り込み"
                                        prop:value=move || solve_penalty_filter.get()
                                        on:change=move |event| {
                                            set_solve_penalty_filter.set(event_target_value(&event));
                                            set_history_page.set(0);
                                        }
                                    >
                                        <option value="all">"全ての記録"</option>
                                        <option value="ok">"OKのみ"</option>
                                        <option value="plus2">"+2のみ"</option>
                                        <option value="dnf">"DNFのみ"</option>
                                    </select>
                                    <select
                                        class="select-input times-date-select"
                                        aria-label="期間で絞り込み"
                                        prop:value=move || solve_date_filter.get()
                                        on:change=move |event| {
                                            set_solve_date_filter.set(event_target_value(&event));
                                            set_history_page.set(0);
                                        }
                                    >
                                        <option value="all">"全期間"</option>
                                        <option value="today">"今日"</option>
                                        <option value="7d">"直近7日"</option>
                                        <option value="30d">"直近30日"</option>
                                        <option value="90d">"直近90日"</option>
                                        <option value="custom">"日付指定"</option>
                                    </select>
                                    {move || if solve_date_filter.get() == "custom" {
                                        view! {
                                            <div class="times-date-range">
                                                <label>
                                                    <span>"開始日"</span>
                                                    <input
                                                        class="session-name-input"
                                                        type="date"
                                                        aria-label="記録の開始日"
                                                        prop:value=move || solve_date_from.get()
                                                        on:input=move |event| {
                                                            set_solve_date_from.set(event_target_value(&event));
                                                            set_history_page.set(0);
                                                        }
                                                    />
                                                </label>
                                                <label>
                                                    <span>"終了日"</span>
                                                    <input
                                                        class="session-name-input"
                                                        type="date"
                                                        aria-label="記録の終了日"
                                                        prop:value=move || solve_date_to.get()
                                                        on:input=move |event| {
                                                            set_solve_date_to.set(event_target_value(&event));
                                                            set_history_page.set(0);
                                                        }
                                                    />
                                                </label>
                                            </div>
                                        }.into_any()
                                    } else {
                                        view! {}.into_any()
                                    }}
                                    <button class="secondary-button" disabled=move || {
                                        solve_search.get().is_empty()
                                            && solve_penalty_filter.get() == "all"
                                            && solve_date_filter.get() == "all"
                                            && solve_date_from.get().is_empty()
                                            && solve_date_to.get().is_empty()
                                    } on:click=move |_| {
                                        set_solve_search.set(String::new());
                                        set_solve_penalty_filter.set("all".to_string());
                                        set_solve_date_filter.set("all".to_string());
                                        set_solve_date_from.set(String::new());
                                        set_solve_date_to.set(String::new());
                                        set_history_page.set(0);
                                    }>"フィルター解除"</button>
                                </div>
                                {move || {
                                    let count = last_deleted_solves.get().len();
                                    if count == 0 {
                                        view! {}.into_any()
                                    } else {
                                        view! {
                                            <div class="undo-deletion-banner">
                                                <span>{format!("{}件の削除を取り消せます", count)}</span>
                                                <button class="secondary-button" on:click=restore_deleted_solves>"元に戻す"</button>
                                            </div>
                                        }.into_any()
                                    }
                                }}
                                <div class="history-pagination">
                                    <span>{move || {
                                        let (page, total_pages, total) = pagination_info();
                                        if total == 0 {
                                            "0件".to_string()
                                        } else {
                                            let first = page * HISTORY_PAGE_SIZE + 1;
                                            let last = (first + HISTORY_PAGE_SIZE - 1).min(total);
                                            format!("{}–{}件 / {}件 · {}/{}ページ", first, last, total, page + 1, total_pages)
                                        }
                                    }}</span>
                                    <div>
                                        <button class="secondary-button" disabled=move || pagination_info().0 == 0 on:click=previous_history_page>"前へ"</button>
                                        <button class="secondary-button" disabled=move || {
                                            let (page, total_pages, _) = pagination_info();
                                            total_pages == 0 || page + 1 >= total_pages
                                        } on:click=next_history_page>"次へ"</button>
                                    </div>
                                </div>
                                <div class="bulk-selection-toolbar">
                                    <span>{selected_solve_count}" 件選択"</span>
                                    <button class="secondary-button" disabled=move || visible_history_count() == 0 on:click=select_visible_solves>"このページを選択"</button>
                                    <button class="secondary-button" disabled=move || visible_history_count() == 0 on:click=select_all_filtered_solves>"検索結果をすべて選択"</button>
                                    <button class="secondary-button" disabled=move || selected_solve_count() == 0 on:click=clear_solve_selection>"選択解除"</button>
                                    <button class="secondary-button" disabled=move || selected_solve_count() == 0 on:click=download_selected_csv>"選択した記録をCSV保存"</button>
                                    <select
                                        class="select-input bulk-target-session-select"
                                        aria-label="選択した記録の移動先"
                                        prop:value=move || bulk_target_session_id.get()
                                        on:change=move |event| set_bulk_target_session_id.set(event_target_value(&event))
                                    >
                                        <option value="">"移動先セッション"</option>
                                        {move || {
                                            let active_id = preferences.get().active_session_id;
                                            preferences.get_untracked().sessions.into_iter()
                                                .filter(|session| session.id != active_id)
                                                .map(|session| {
                                                    let session_id = session.id;
                                                    let session_name = session.name;
                                                    view! { <option value=session_id>{session_name}</option> }
                                                })
                                                .collect_view()
                                        }}
                                    </select>
                                    <button
                                        class="secondary-button"
                                        disabled=move || selected_solve_count() == 0 || bulk_target_session_id.get().is_empty() || matches!(phase.get(), TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection)
                                        on:click=move_selected_solves
                                    >"選択した記録を移動"</button>
                                    <button class="secondary-button" disabled=move || selected_solve_count() == 0 || matches!(phase.get(), TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection) on:click=move |event| bulk_penalty_ok.get_value()(event)>"OK"</button>
                                    <button class="secondary-button" disabled=move || selected_solve_count() == 0 || matches!(phase.get(), TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection) on:click=move |event| bulk_penalty_plus_two.get_value()(event)>"+2"</button>
                                    <button class="secondary-button bulk-dnf-button" disabled=move || selected_solve_count() == 0 || matches!(phase.get(), TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection) on:click=move |event| bulk_penalty_dnf.get_value()(event)>"DNF"</button>
                                    <button class="danger-button" disabled=move || selected_solve_count() == 0 || matches!(phase.get(), TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection) on:click=delete_selected_solves>"選択した記録を削除"</button>
                                </div>
                                <section class="panel times-panel">
                                    <div class="times-header"><span>"選択 / 番号"</span><span>"タイム"</span><span>"スクランブル"</span><span>"操作"</span></div>
                                    {move || {
                                        let entries = paginated_solves();
                                        let personal_best_ms = puzzle_solves().iter().filter_map(stats::normalized_time_ms).min();
                                        let session_best_ms = selected_solves().iter().filter_map(stats::normalized_time_ms).min();
                                        if entries.is_empty() {
                                            view! { <div class="empty-state"><strong>"まだ記録がありません"</strong><span>"タイマーで計測すると、ここに結果が追加されます。"</span></div> }.into_any()
                                        } else {
                                            entries.iter().enumerate().map(|(index, solve)| {
                                                let solve_id = solve.id;
                                                let solve_number = selected_solves().iter().position(|entry| entry.id == solve_id).map(|position| position + 1).unwrap_or(index + 1);
                                                let solve_time_ms = solve.time_ms;
                                                let penalty = solve.penalty;
                                                let puzzle_key = solve.puzzle_key.clone();
                                                let scramble_text = solve.scramble.clone();
                                                let replay_scramble = scramble_text.clone();
                                                let replay_puzzle_key = puzzle_key.clone();
                                                let replay_is_available = !replay_scramble.trim().is_empty();
                                                let time_text = solve_label(solve);
                                                let timestamp_text = local_datetime_label(solve.timestamp_ms);
                                                let tps_text = stats::turns_per_second_hundredths(solve)
                                                    .map(|tps| format!("TPS {:.2}", tps as f64 / 100.0));
                                                let phase_summary = stats::phase_durations_ms(solve).iter().enumerate()
                                                    .map(|(index, duration)| format!("{}: {}", index + 1, timer::format_time_ms(*duration)))
                                                    .collect::<Vec<_>>().join(" / ");
                                                let normalized_time = stats::normalized_time_ms(solve);
                                                let is_personal_best = normalized_time.is_some_and(|time| Some(time) == personal_best_ms);
                                                let is_session_best = !is_personal_best
                                                    && normalized_time.is_some_and(|time| Some(time) == session_best_ms);
                                                view! {
                                                    <div class="times-row">
                                                        <div class="row-number-cell">
                                                            <button
                                                                class="row-select"
                                                                class:chosen=move || selected_solve_ids.get().contains(&solve_id)
                                                                title="記録を選択 / 解除"
                                                                aria-label="記録を選択または解除"
                                                                on:click=move |_| toggle_solve_selection(solve_id)
                                                            >{move || if selected_solve_ids.get().contains(&solve_id) { "✓".to_string() } else { "□".to_string() }}</button>
                                                            <span class="row-number">{format!("{:03}", solve_number)}</span>
                                                        </div>
                                                        <div class="row-time-cell">
                                                            <strong class="row-time">{time_text}</strong>
                                                            <small class="solve-timestamp">{timestamp_text}</small>
                                                            {if let Some(tps) = tps_text {
                                                                view! { <small class="solve-tps">{tps}</small> }.into_any()
                                                            } else {
                                                                view! {}.into_any()
                                                            }}
                                                            {if !phase_summary.is_empty() {
                                                                view! { <small class="phase-split-summary">{format!("区間 {}", phase_summary)}</small> }.into_any()
                                                            } else {
                                                                view! {}.into_any()
                                                            }}
                                                            {if is_personal_best {
                                                                view! { <span class="pb-tag">"PB"</span> }.into_any()
                                                            } else if is_session_best {
                                                                view! { <span class="sb-tag">"SB"</span> }.into_any()
                                                            } else {
                                                                view! {}.into_any()
                                                            }}
                                                        </div>
                                                        <div class="row-scramble-cell">
                                                            <span class="row-scramble" title=scramble_text.clone()>{scramble_text.clone()}</span>
                                                            <input
                                                                class="solve-comment-input"
                                                                type="text"
                                                                maxlength="120"
                                                                placeholder="コメントを追加"
                                                                prop:value=solve.comment.clone()
                                                                aria-label="試技コメント"
                                                                on:change=move |event| update_solve_comment(solves, set_solves, set_solve_storage_error, solve_id, event_target_value(&event))
                                                            />
                                                        </div>
                                                        <div class="row-actions">
                                                            <button
                                                                class="row-replay"
                                                                title="このスクランブルをタイマーで再現"
                                                                aria-label="このスクランブルをタイマーで再現"
                                                                disabled=move || matches!(phase.get(), TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection) || !replay_is_available
                                                                on:click=move |_| {
                                                                    if matches!(phase.get_untracked(), TimerPhase::Running | TimerPhase::Armed | TimerPhase::Inspection) {
                                                                        set_status_message.set("計測中はスクランブルを切り替えられません".to_string());
                                                                        return;
                                                                    }
                                                                    let Some(choice) = PUZZLES.iter().copied()
                                                                        .find(|puzzle| puzzle.key == replay_puzzle_key)
                                                                    else {
                                                                        set_status_message.set("この種目は現在利用できません".to_string());
                                                                        return;
                                                                    };
                                                                    if let Err(error) = scramble::validate_scramble(choice, &replay_scramble) {
                                                                        set_status_message.set(format!("スクランブルを再現できません: {error}"));
                                                                        return;
                                                                    }

                                                                    set_selected_puzzle.set(choice);
                                                                    crate::scramble_worker::start_prefetch(choice);
                                                                    update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| {
                                                                        current.active_puzzle_key = replay_puzzle_key.clone();
                                                                    });
                                                                    let mut history = scramble_history.get_untracked();
                                                                    if history.last() != Some(&replay_scramble) {
                                                                        history.push(replay_scramble.clone());
                                                                        if history.len() > 100 {
                                                                            history.remove(0);
                                                                        }
                                                                    }
                                                                    set_scramble_history_index.set(history.len().saturating_sub(1));
                                                                    set_scramble_history.set(history);
                                                                    set_scramble.set(replay_scramble.clone());
                                                                    set_active_page.set(Page::Timer);
                                                                    set_status_message.set("過去のスクランブルを再現しました。次の試技は現在のセッションに追加されます".to_string());
                                                                }
                                                            >"↻"</button>
                                                            <button class="row-edit" title="タイムを編集" aria-label="タイムを編集" on:click=move |_| start_edit_solve(solve_id, solve_time_ms)>"✎"</button>
                                                            <button class:chosen=penalty == Penalty::None title="OK" on:click=move |_| update_solve_penalty(solves, set_solves, set_solve_storage_error, solve_id, Penalty::None)>"OK"</button>
                                                            <button class:chosen=penalty == Penalty::PlusTwo title="+2" on:click=move |_| update_solve_penalty(solves, set_solves, set_solve_storage_error, solve_id, Penalty::PlusTwo)>"+2"</button>
                                                            <button class:chosen=penalty == Penalty::Dnf title="DNF" on:click=move |_| update_solve_penalty(solves, set_solves, set_solve_storage_error, solve_id, Penalty::Dnf)>"DNF"</button>
                                                            <button class="row-delete" title="記録を削除" on:click=move |_| delete_single_solve(solve_id)>"×"</button>
                                                        </div>
                                                    </div>
                                                }
                                            }).collect_view().into_any()
                                        }
                                    }}
                                </section>
                            </section>
                        }.into_any(),

                        Page::Sessions => view! {
                            <section class="content-page">
                                <div class="page-heading">
                                    <div>
                                        <div class="eyebrow">"練習 / データ整理"</div>
                                        <h1>"セッション"</h1>
                                        <p>"練習日や目的ごとに記録を分けて管理します。"</p>
                                    </div>
                                    <span class="session-pill">{move || preferences.get().sessions.len()}" セッション"</span>
                                </div>
                                <div class="stats-overview">
                                    <div class="stat-tile panel"><span>"現在のセッション"</span><strong>{current_session_name}</strong><small>"選択中の記録先"</small></div>
                                    <div class="stat-tile panel"><span>"現在の種目の記録"</span><strong>{history_count}</strong><small>"選択中のセッション内"</small></div>
                                </div>
                                <div class="session-manager-grid">
                                    <section class="panel session-manager-card">
                                        <div class="settings-card-heading">
                                            <div class="settings-symbol">"＋"</div>
                                            <div><h2>"新しいセッション"</h2><p>"新しい練習記録の保存先を作成します。"</p></div>
                                        </div>
                                        <input
                                            class="session-name-input"
                                            type="text"
                                            maxlength="32"
                                            placeholder="セッション名（省略可）"
                                            prop:value=move || new_session_name.get()
                                            on:input=move |event| set_new_session_name.set(event_target_value(&event))
                                        />
                                        <button class="primary-button" on:click=create_session>"セッションを作成"</button>
                                        <div class="session-action-divider"></div>
                                        <div class="session-form-label">"現在のセッション名を変更"</div>
                                        <input
                                            class="session-name-input"
                                            type="text"
                                            maxlength="32"
                                            placeholder="新しいセッション名"
                                            prop:value=move || rename_session_name.get()
                                            on:input=move |event| set_rename_session_name.set(event_target_value(&event))
                                        />
                                        <button
                                            class="secondary-button"
                                            disabled=move || rename_session_name.get().trim().is_empty()
                                            on:click=rename_session
                                        >"名前を変更"</button>
                                        <small>"最大50個まで作成できます。"</small>
                                    </section>
                                    <section class="panel session-manager-card">
                                        <div class="settings-card-heading">
                                            <div class="settings-symbol">"▤"</div>
                                            <div><h2>"セッション一覧"</h2><p>"選択したセッションの記録だけがタイム詳細と統計に表示されます。"</p></div>
                                        </div>
                                        <div class="session-list">
                                            {move || {
                                                let current = preferences.get();
                                                let active_id = current.active_session_id.clone();
                                                current.sessions.into_iter().map(|session| {
                                                    let session_id = session.id.clone();
                                                    let session_name = session.name.clone();
                                                    let active = session_id == active_id;
                                                    view! {
                                                        <button
                                                            class="session-list-item"
                                                            class:session-list-active=active
                                                            on:click=move |_| select_session(session_id.clone())
                                                        >
                                                            <span>{session_name}</span>
                                                            <small>{if active { "使用中".to_string() } else { "切り替え".to_string() }}</small>
                                                        </button>
                                                    }
                                                }).collect_view()
                                            }}
                                        </div>
                                        <button
                                            class="secondary-button danger-button"
                                            disabled=move || preferences.get().sessions.len() <= 1
                                            on:click=delete_session
                                        >"現在のセッションを削除"</button>
                                    </section>
                                </div>
                                <div class="session-reorganization-grid">
                                    <section class="panel session-manager-card">
                                        <div class="settings-card-heading">
                                            <div class="settings-symbol">"⇄"</div>
                                            <div><h2>"セッションを統合"</h2><p>"別のセッションの記録を現在のセッションへまとめます。記録内容は保持され、統合元だけが一覧から削除されます。"</p></div>
                                        </div>
                                        <label class="session-form-label" for="merge-session-source">"統合するセッション"</label>
                                        <select
                                            id="merge-session-source"
                                            class="select-input session-name-input"
                                            prop:value=move || merge_source_session_id.get()
                                            on:change=move |event| set_merge_source_session_id.set(event_target_value(&event))
                                        >
                                            <option value="">"統合元を選択"</option>
                                            {move || {
                                                let active_id = preferences.get().active_session_id;
                                                preferences.get_untracked().sessions.into_iter()
                                                    .filter(|session| session.id != active_id)
                                                    .map(|session| {
                                                        let session_id = session.id;
                                                        let session_name = session.name;
                                                        view! { <option value=session_id>{session_name}</option> }
                                                    })
                                                    .collect_view()
                                            }}
                                        </select>
                                        <button
                                            class="secondary-button danger-button"
                                            disabled=move || merge_source_session_id.get().is_empty()
                                            on:click=merge_session
                                        >"選択したセッションを統合"</button>
                                    </section>
                                    <section class="panel session-manager-card">
                                        <div class="settings-card-heading">
                                            <div class="settings-symbol">"↗"</div>
                                            <div><h2>"セッションを分割"</h2><p>"現在のセッションから新しい記録先へ、最新の試技を移動します。種目をまたいで記録されている場合も対象です。"</p></div>
                                        </div>
                                        <label class="session-form-label" for="split-session-name">"新しいセッション名（任意）"</label>
                                        <input
                                            id="split-session-name"
                                            class="session-name-input"
                                            type="text"
                                            maxlength="32"
                                            placeholder="例: 後半の練習"
                                            prop:value=move || split_session_name.get()
                                            on:input=move |event| set_split_session_name.set(event_target_value(&event))
                                        />
                                        <label class="session-form-label" for="split-session-count">"移動する最新の試技数"</label>
                                        <input
                                            id="split-session-count"
                                            class="session-name-input"
                                            type="number"
                                            min="1"
                                            max="2000"
                                            prop:value=move || split_session_count.get()
                                            on:input=move |event| set_split_session_count.set(event_target_value(&event))
                                        />
                                        <button
                                            class="primary-button"
                                            disabled=move || split_session_count.get().trim().is_empty()
                                            on:click=split_session
                                        >"新しいセッションへ分割"</button>
                                        <small>"最大50セッション。分割後は作成したセッションが選択されます。"</small>
                                    </section>
                                </div>
                            </section>
                        }.into_any(),

                        Page::Statistics => view! {
                            <section class="content-page">
                                <div class="page-heading">
                                    <div><div class="eyebrow">"分析 / パフォーマンス"</div><h1>"統計"</h1><p>"記録の傾向と自己ベストをまとめて確認します。"</p></div>
                                    <div class="times-toolbar">
                                        <select
                                            class="select-input stats-scope-select"
                                            aria-label="統計の集計範囲"
                                            prop:value=move || stats_scope.get()
                                            on:change=move |event| set_stats_scope.set(event_target_value(&event))
                                        >
                                            <option value="session">"現在のセッション"</option>
                                            <option value="all">"全セッション"</option>
                                        </select>
                                        <button class="secondary-button" on:click=move |_| navigate(Page::Sessions)>"セッション管理"</button>
                                    </div>
                                </div>
                                <div class="stats-overview">
                                    <div class="stat-tile panel"><span>"記録数"</span><strong>{analysis_history_count}</strong><small>"選択した集計範囲の試技"</small></div>
                                    <div class="stat-tile panel"><span>"ベストシングル"</span><strong>{best_display}</strong><small>"最速の有効タイム"</small></div>
                                    <div class="stat-tile panel"><span>"現在のAO5"</span><strong>{ao5_display}</strong><small>"直近5回の平均"</small></div>
                                    <div class="stat-tile panel"><span>"現在のAO12"</span><strong>{ao12_display}</strong><small>"直近12回の平均"</small></div>
                                    <div class="stat-tile panel"><span>"現在のAO50"</span><strong>{move || stat().ao50_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"直近50回の平均"</small></div>
                                    <div class="stat-tile panel"><span>"現在のAO100"</span><strong>{move || stat().ao100_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"直近100回の平均"</small></div>
                                    <div class="stat-tile panel"><span>"現在のAO1000"</span><strong>{move || stat().ao1000_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"直近1,000回の平均"</small></div>
                                    <div class="stat-tile panel custom-average-tile">
                                        <div class="custom-average-heading">
                                            <label for="custom-average-count">"カスタム平均"</label>
                                            <select
                                                id="custom-average-count"
                                                class="select-input"
                                                aria-label="カスタム平均の試技数"
                                                prop:value=move || custom_average_count.get()
                                                on:change=move |event| set_custom_average_count.set(event_target_value(&event))
                                            >
                                                <option value="5">"AO5"</option>
                                                <option value="12">"AO12"</option>
                                                <option value="25">"AO25"</option>
                                                <option value="50">"AO50"</option>
                                                <option value="100">"AO100"</option>
                                                <option value="200">"AO200"</option>
                                                <option value="500">"AO500"</option>
                                                <option value="1000">"AO1000"</option>
                                            </select>
                                        </div>
                                        <strong>{move || custom_average().map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong>
                                        <small>"選択した直近N回のWCA方式平均"</small>
                                    </div>
                                    <div class="stat-tile panel"><span>"平均タイム"</span><strong>{mean_display}</strong><small>"DNFを除く平均"</small></div>
                                    <div class="stat-tile panel"><span>"平均TPS"</span><strong>{move || stat().mean_tps_hundredths.map(|value| format!("{:.2}", value as f64 / 100.0)).unwrap_or_else(|| "—".to_string())}</strong><small>"スクランブルの手数 / 計測時間"</small></div>
                                    <div class="stat-tile panel"><span>"ベストTPS"</span><strong>{move || stat().best_tps_hundredths.map(|value| format!("{:.2}", value as f64 / 100.0)).unwrap_or_else(|| "—".to_string())}</strong><small>"最も高い1試技のTPS"</small></div>
                                    <div class="stat-tile panel"><span>"総計計測時間"</span><strong>{move || timer::format_time_ms(stat().total_time_ms)}</strong><small>"+2を含めない実計測時間"</small></div>
                                    <div class="stat-tile panel"><span>"現在のMo3"</span><strong>{move || stat().mean3_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"直近3回・DNF時はDNF"</small></div>
                                    <div class="stat-tile panel"><span>"ベストMo3"</span><strong>{move || stat().best_mean3_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"最良の平均3回"</small></div>
                                    <div class="stat-tile panel"><span>"ワーストMo3"</span><strong>{move || stat().worst_mean3_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"最遅の平均3回"</small></div>
                                    <div class="stat-tile panel"><span>"ベストAO5"</span><strong>{move || stat().best_ao5_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"過去の最良AO5"</small></div>
                                    <div class="stat-tile panel"><span>"ワーストAO5"</span><strong>{move || stat().worst_ao5_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"過去の最遅AO5"</small></div>
                                    <div class="stat-tile panel"><span>"DNF"</span><strong>{move || stat().dnf_count}</strong><small>"失格記録数"</small></div>
                                    <div class="stat-tile panel"><span>"DNF率"</span><strong>{move || stat().dnf_rate_tenths_percent.map(|rate| format!("{}.{:01}%", rate / 10, rate % 10)).unwrap_or_else(|| "—".to_string())}</strong><small>"全試技に占める割合"</small></div>
                                    <div class="stat-tile panel"><span>"有効記録"</span><strong>{move || analysis_solves().iter().filter(|solve| solve.penalty != Penalty::Dnf).count()}</strong><small>"DNFを除外"</small></div>
                                    <div class="stat-tile panel"><span>"ベストAO12"</span><strong>{move || stat().best_ao12_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"過去の最良AO12"</small></div>
                                    <div class="stat-tile panel"><span>"ワーストAO12"</span><strong>{move || stat().worst_ao12_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"過去の最遅AO12"</small></div>
                                    <div class="stat-tile panel"><span>"ベストAO50"</span><strong>{move || stat().best_ao50_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"過去の最良AO50"</small></div>
                                    <div class="stat-tile panel"><span>"ワーストAO50"</span><strong>{move || stat().worst_ao50_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"過去の最遅AO50"</small></div>
                                    <div class="stat-tile panel"><span>"ベストAO100"</span><strong>{move || stat().best_ao100_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"過去の最良AO100"</small></div>
                                    <div class="stat-tile panel"><span>"ワーストAO100"</span><strong>{move || stat().worst_ao100_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"過去の最遅AO100"</small></div>
                                    <div class="stat-tile panel"><span>"ベストAO1000"</span><strong>{move || stat().best_ao1000_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"過去の最良AO1000"</small></div>
                                    <div class="stat-tile panel"><span>"ワーストAO1000"</span><strong>{move || stat().worst_ao1000_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"過去の最遅AO1000"</small></div>

                                    <div class="stat-tile panel"><span>"中央値"</span><strong>{move || stat().median_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"有効記録の中央値"</small></div>
                                    <div class="stat-tile panel"><span>"ワーストシングル"</span><strong>{move || stat().worst_single_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"最も遅い有効タイム"</small></div>
                                    <div class="stat-tile panel"><span>"次のシングルPB"</span><strong>{move || next_single_pb_target().map(|time| format!("≤ {}", timer::format_time_ms(time))).unwrap_or_else(|| "—".to_string())}</strong><small>"次の記録がこのタイム以下でPB"</small></div>
                                    <div class="stat-tile panel"><span>"次のAO5 PB"</span><strong>{move || match next_ao5_pb_target() {
                                        Some(stats::NextAo5Target::Time(time)) => format!("≤ {}", timer::format_time_ms(time)),
                                        Some(stats::NextAo5Target::Impossible) => "更新不可".to_string(),
                                        None => "—".to_string(),
                                    }}</strong><small>"次の5回平均でベストAO5を更新する目安"</small></div>
                                    <div class="stat-tile panel"><span>"標準偏差"</span><strong>{move || stat().stddev_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong><small>"小さいほど安定"</small></div>
                                    <div class="stat-tile panel"><span>"+2"</span><strong>{move || stat().plus_two_count}</strong><small>"ペナルティ件数"</small></div>
                                    <div class="stat-tile panel goal-stat-tile">
                                        <span>"目標シングル"</span>
                                        <strong>{move || preferences.get().target_single_ms.map(timer::format_time_ms).unwrap_or_else(|| "未設定".to_string())}</strong>
                                        <small>{move || match (preferences.get().target_single_ms, stat().best_single_ms) {
                                            (Some(target), Some(best)) if best <= target => "達成".to_string(),
                                            (Some(target), Some(best)) => format!("あと {}", timer::format_time_ms(best.saturating_sub(target))),
                                            (Some(_), None) => "有効記録が必要".to_string(),
                                            (None, _) => "設定から目標を登録".to_string(),
                                        }}</small>
                                    </div>
                                    <div class="stat-tile panel goal-stat-tile">
                                        <span>"目標AO5"</span>
                                        <strong>{move || preferences.get().target_ao5_ms.map(timer::format_time_ms).unwrap_or_else(|| "未設定".to_string())}</strong>
                                        <small>{move || match (preferences.get().target_ao5_ms, stat().ao5_ms) {
                                            (Some(target), Some(current)) if current <= target => "達成".to_string(),
                                            (Some(target), Some(current)) => format!("あと {}", timer::format_time_ms(current.saturating_sub(target))),
                                            (Some(_), None) => "5回以上の記録が必要".to_string(),
                                            (None, _) => "設定から目標を登録".to_string(),
                                        }}</small>
                                    </div>
                                </div>
                                <section class="panel activity-panel">
                                    <div class="distribution-heading">
                                        <div class="side-heading"><span>"練習アクティビティ"</span><span class="muted-count">"直近42日"</span></div>
                                    </div>
                                    {move || {
                                        let activity = practice_activity();
                                        let today_day = activity.today_day;
                                        let padding = activity.daily_counts.first()
                                            .map(|(day, _)| (*day + 4).rem_euclid(7) as usize)
                                            .unwrap_or(0);
                                        let last_7 = activity.last_7_solves;
                                        let last_30 = activity.last_30_solves;
                                        let today_solves = activity.today_solves;
                                        let today_time = timer::format_time_ms(activity.today_time_ms);
                                        let last_7_time = timer::format_time_ms(activity.last_7_time_ms);
                                        let last_30_time = timer::format_time_ms(activity.last_30_time_ms);
                                        let daily_goal = preferences.get().daily_solve_goal;
                                        let daily_goal_label = if daily_goal == 0 { "—".to_string() } else { daily_goal.to_string() };
                                        let daily_goal_progress = if daily_goal == 0 {
                                            0.0
                                        } else {
                                            (today_solves as f64 / daily_goal as f64 * 100.0).min(100.0)
                                        };
                                        let active_days = activity.active_days_30;
                                        let current_streak = activity.current_streak_days;
                                        let longest_streak = activity.longest_streak_days;
                                        let cells = std::iter::repeat(None::<(i64, usize)>)
                                            .take(padding)
                                            .chain(activity.daily_counts.into_iter().map(Some))
                                            .collect::<Vec<_>>();
                                        let weekdays = ["日", "月", "火", "水", "木", "金", "土"]
                                            .into_iter()
                                            .map(|day| view! { <span class="activity-weekday">{day}</span> })
                                            .collect_view();
                                        let cell_views = cells.into_iter().map(|cell| {
                                            match cell {
                                                Some((day, count)) => {
                                                    let level = if count == 0 { 0 } else if count == 1 { 1 } else if count <= 4 { 2 } else { 3 };
                                                    let title = format!("{}日前 · {}件", today_day - day, count);
                                                    view! {
                                                        <span
                                                            class=format!("activity-cell activity-level-{level}")
                                                            title=title.clone()
                                                            aria-label=title
                                                        ></span>
                                                    }.into_any()
                                                }
                                                None => view! { <span class="activity-cell activity-empty"></span> }.into_any(),
                                            }
                                        }).collect_view();
                                        view! {
                                            <div class="activity-metrics">
                                                <div class="activity-metric"><small>"直近7日"</small><strong>{last_7}" 回"</strong></div>
                                                <div class="activity-metric"><small>"直近30日"</small><strong>{last_30}" 回"</strong></div>
                                                <div class="activity-metric"><small>"活動日数 / 30日"</small><strong>{active_days}" 日"</strong></div>
                                                <div class="activity-metric"><small>"現在の連続日数"</small><strong>{current_streak}" 日"</strong></div>
                                                <div class="activity-metric"><small>"最長連続日数"</small><strong>{longest_streak}" 日"</strong></div>
                                                <div class="activity-metric"><small>"今日の計測時間"</small><strong>{today_time}</strong></div>
                                                <div class="activity-metric"><small>"直近7日の計測時間"</small><strong>{last_7_time}</strong></div>
                                                <div class="activity-metric"><small>"直近30日の計測時間"</small><strong>{last_30_time}</strong></div>
                                                <div class="activity-metric activity-goal-metric">
                                                    <small>"今日 / 目標試技数"</small>
                                                    <strong>{format!("{} / {}", today_solves, daily_goal_label)}</strong>
                                                    <div class="activity-goal-track"><span style=format!("width:{daily_goal_progress:.1}%")></span></div>
                                                </div>
                                            </div>
                                            <div class="activity-calendar">
                                                <div class="activity-weekdays">{weekdays}</div>
                                                <div class="activity-heatmap">{cell_views}</div>
                                            </div>
                                            <div class="activity-legend">
                                                <span>"少ない"</span><i class="activity-level-0"></i><i class="activity-level-1"></i><i class="activity-level-2"></i><i class="activity-level-3"></i><span>"多い"</span>
                                                <small>"1マス = 1日 / 現在の種目・セッション"</small>
                                            </div>
                                        }.into_any()
                                    }}
                                </section>
                                <div class="panel distribution-panel">
                                    <div class="distribution-heading">
                                        <div class="side-heading"><span>"タイム分布"</span><span class="muted-count">"DNF除外"</span></div>
                                        <label class="distribution-size-control">
                                            <span>"幅"</span>
                                            <select
                                                class="select-input"
                                                aria-label="タイム分布の幅"
                                                prop:value=move || distribution_bucket_ms.get().to_string()
                                                on:change=move |event| {
                                                    let value = event_target_value(&event).parse::<u64>().unwrap_or(5_000);
                                                    if matches!(value, 2_000 | 5_000 | 10_000) {
                                                        set_distribution_bucket_ms.set(value);
                                                    }
                                                }
                                            >
                                                <option value="2000">"2秒"</option>
                                                <option value="5000">"5秒"</option>
                                                <option value="10000">"10秒"</option>
                                            </select>
                                        </label>
                                    </div>
                                    {move || {
                                        let buckets = distribution();
                                        if buckets.is_empty() {
                                            view! { <div class="empty-state"><strong>"分布データがありません"</strong><span>"有効な記録が増えるとここに表示されます。"</span></div> }.into_any()
                                        } else {
                                            let maximum = buckets.iter().map(|(_, count)| *count).max().unwrap_or(1).max(1) as f64;
                                            buckets.iter().map(|(start, count)| {
                                                let height = (*count as f64 / maximum * 100.0).max(6.0);
                                                view! {
                                                    <div class="distribution-column" title=format!("{}〜{} · {}件", timer::format_time_ms(*start), timer::format_time_ms(*start + 4_999), count)>
                                                        <div class="distribution-bar-wrap"><div class="distribution-bar" style=format!("height:{height:.1}%")></div></div>
                                                        <strong>{*count}</strong>
                                                        <small>{timer::format_time_ms(*start)}</small>
                                                    </div>
                                                }
                                            }).collect_view().into_any()
                                        }
                                    }}
                                </div>
                                <div class="analytics-grid">
                                    <section class="panel analytics-panel">
                                        <div class="side-heading"><span>"直近12回の推移"</span><span class="muted-count">"記録順"</span></div>
                                        <div class="bar-chart">
                                            {move || {
                                                let mut recent: Vec<u64> = analysis_solves().iter().rev().take(12).filter_map(Solve::effective_time_ms).collect();
                                                recent.reverse();
                                                let maximum = recent.iter().copied().max().unwrap_or(1).max(1) as f64;
                                                recent.into_iter().enumerate().map(|(index, value)| {
                                                    let height = ((value as f64 / maximum) * 84.0).max(7.0);
                                                    view! { <div class="chart-column" title=format!("{}回目 · {}", index + 1, timer::format_time_ms(value))><div class="chart-bar" style=format!("height:{height:.1}%")></div><span>{index + 1}</span></div> }
                                                }).collect_view()
                                            }}
                                        </div>
                                        <div class="chart-caption"><span>"速い"</span><span>"試技順 →"</span><span>"遅い"</span></div>
                                    </section>
                                    <section class="panel breakdown-panel">
                                        <div class="side-heading"><span>"平均の計算"</span></div>
                                        <div class="breakdown-row"><span>"AO5"</span><strong>"最速1件・最遅1件を除外"</strong></div>
                                        <div class="breakdown-row"><span>"AO12"</span><strong>"最速1件・最遅1件を除外"</strong></div>
                                        <div class="breakdown-row"><span>"+2"</span><strong>"2秒を加算"</strong></div>
                                        <div class="breakdown-row"><span>"DNF"</span><strong>"平均に残るとDNF"</strong></div>
                                    </section>
                                </div>
                                <div class="analytics-grid rolling-analytics-grid">
                                    <section class="panel analytics-panel">
                                        <div class="side-heading"><span>"ローリングAO5"</span><span class="muted-count">"直近20ウィンドウ"</span></div>
                                        <div class="bar-chart">
                                            {move || {
                                                let values = rolling_ao5();
                                                if values.is_empty() {
                                                    view! { <div class="empty-state"><span>"AO5の推移には5回以上の記録が必要です。"</span></div> }.into_any()
                                                } else {
                                                    let maximum = values.iter().flatten().copied().max().unwrap_or(1).max(1) as f64;
                                                    values.into_iter().enumerate().map(|(index, value)| {
                                                        match value {
                                                            Some(milliseconds) => {
                                                                let height = (milliseconds as f64 / maximum * 84.0).max(7.0);
                                                                view! {
                                                                    <div class="chart-column" title=format!("AO5 · {}回目 · {}", index + 1, timer::format_time_ms(milliseconds))>
                                                                        <div class="chart-bar" style=format!("height:{height:.1}%")></div>
                                                                        <span>{index + 1}</span>
                                                                    </div>
                                                                }.into_any()
                                                            }
                                                            None => view! {
                                                                <div class="chart-column chart-column-dnf" title="DNFを含むため算出できません">
                                                                    <div class="chart-bar chart-bar-dnf" style="height:7%"></div>
                                                                    <span>{index + 1}</span>
                                                                </div>
                                                            }.into_any(),
                                                        }
                                                    }).collect_view().into_any()
                                                }
                                            }}
                                        </div>
                                        <div class="chart-caption"><span>"速い"</span><span>"古い → 新しい"</span><span>"遅い"</span></div>
                                    </section>
                                    <section class="panel analytics-panel">
                                        <div class="side-heading"><span>"ローリングAO12"</span><span class="muted-count">"直近20ウィンドウ"</span></div>
                                        <div class="bar-chart">
                                            {move || {
                                                let values = rolling_ao12();
                                                if values.is_empty() {
                                                    view! { <div class="empty-state"><span>"AO12の推移には12回以上の記録が必要です。"</span></div> }.into_any()
                                                } else {
                                                    let maximum = values.iter().flatten().copied().max().unwrap_or(1).max(1) as f64;
                                                    values.into_iter().enumerate().map(|(index, value)| {
                                                        match value {
                                                            Some(milliseconds) => {
                                                                let height = (milliseconds as f64 / maximum * 84.0).max(7.0);
                                                                view! {
                                                                    <div class="chart-column" title=format!("AO12 · {}回目 · {}", index + 1, timer::format_time_ms(milliseconds))>
                                                                        <div class="chart-bar" style=format!("height:{height:.1}%")></div>
                                                                        <span>{index + 1}</span>
                                                                    </div>
                                                                }.into_any()
                                                            }
                                                            None => view! {
                                                                <div class="chart-column chart-column-dnf" title="DNFを含むため算出できません">
                                                                    <div class="chart-bar chart-bar-dnf" style="height:7%"></div>
                                                                    <span>{index + 1}</span>
                                                                </div>
                                                            }.into_any(),
                                                        }
                                                    }).collect_view().into_any()
                                                }
                                            }}
                                        </div>
                                        <div class="chart-caption"><span>"速い"</span><span>"古い → 新しい"</span><span>"遅い"</span></div>
                                    </section>
                                </div>
                                <section class="panel pb-progress-panel">
                                    <div class="side-heading">
                                        <span>"単発PBの更新履歴"</span>
                                        <span class="muted-count">{move || format!("{}回", personal_best_progress().len())}</span>
                                    </div>
                                    <p class="comparison-description">"記録日時順に、単発ベストが更新された試技を表示します。DNFはPB判定から除外します。"</p>
                                    {move || {
                                        let points = personal_best_progress();
                                        if points.is_empty() {
                                            view! { <div class="empty-state"><span>"PBを記録できる試技がありません。"</span></div> }.into_any()
                                        } else {
                                            let total = points.len();
                                            let rows = points.into_iter().rev().take(10).map(|point| {
                                                let date = local_date_label(point.timestamp_ms);
                                                let time = timer::format_time_ms(point.time_ms);
                                                let improvement = point.improvement_ms
                                                    .map(|value| format!("-{}", timer::format_time_ms(value)))
                                                    .unwrap_or_else(|| "初PB".to_string());
                                                view! {
                                                    <div class="pb-progress-row">
                                                        <span><small>"試技"</small>{format!("#{}", point.attempt_number)}</span>
                                                        <span><small>"日付"</small>{date}</span>
                                                        <strong>{time}</strong>
                                                        <span class="pb-improvement"><small>"更新幅"</small>{improvement}</span>
                                                    </div>
                                                }
                                            }).collect_view();
                                            view! {
                                                <div class="pb-progress-summary">
                                                    <strong>{total}" 回"</strong>
                                                    <small>"単発PBを更新"</small>
                                                </div>
                                                <div class="pb-progress-list">
                                                    <div class="pb-progress-header">
                                                        <span>"試技"</span><span>"日付"</span><span>"PBタイム"</span><span>"更新幅"</span>
                                                    </div>
                                                    {rows}
                                                </div>
                                            }.into_any()
                                        }
                                    }}
                                </section>
                                <section class="panel phase-statistics-panel">
                                    <div class="side-heading">
                                        <span>"区間タイム分析"</span>
                                        <span class="muted-count">"区間記録がある試技のみ"</span>
                                    </div>
                                    <p class="comparison-description">"Ctrl + Enterで記録した区間タイムを、各区間の平均・中央値・ベスト・ワーストで比較します。"</p>
                                    {move || {
                                        let phases = phase_statistics();
                                        if phases.is_empty() {
                                            view! { <div class="empty-state"><span>"区間タイムの記録がありません。計測中にCtrl + Enterで区間を記録すると分析できます。"</span></div> }.into_any()
                                        } else {
                                            let rows = phases.into_iter().map(|phase| {
                                                let mean = phase.mean_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string());
                                                let median = phase.median_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string());
                                                let best = phase.best_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string());
                                                let worst = phase.worst_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string());
                                                let stddev = phase.stddev_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string());
                                                view! {
                                                    <div class="phase-stat-row">
                                                        <strong>{format!("区間 {}", phase.phase_number)}</strong>
                                                        <span><small>"件数"</small>{phase.samples}</span>
                                                        <span><small>"平均"</small>{mean}</span>
                                                        <span><small>"中央値"</small>{median}</span>
                                                        <span><small>"ベスト"</small>{best}</span>
                                                        <span><small>"ワースト"</small>{worst}</span>
                                                        <span><small>"標準偏差"</small>{stddev}</span>
                                                    </div>
                                                }
                                            }).collect_view();
                                            view! {
                                                <div class="phase-statistics-table">
                                                    <div class="phase-stat-header">
                                                        <span>"区間"</span><span>"件数"</span><span>"平均"</span><span>"中央値"</span><span>"ベスト"</span><span>"ワースト"</span><span>"標準偏差"</span>
                                                    </div>
                                                    {rows}
                                                </div>
                                            }.into_any()
                                        }
                                    }}
                                </section>
                                <section class="panel comparison-panel">
                                    <div class="side-heading">
                                        <span>"セッション比較"</span>
                                        <span class="muted-count">"同じ種目 · 全セッション"</span>
                                    </div>
                                    <p class="comparison-description">"セッションを切り替えずに、練習ごとの記録を比較できます。"</p>
                                    {move || {
                                        let entries = session_comparison()
                                            .into_iter()
                                            .filter(|entry| entry.solve_count > 0)
                                            .collect::<Vec<_>>();
                                        if entries.is_empty() {
                                            view! { <div class="empty-state"><span>"比較できる記録がありません。"</span></div> }.into_any()
                                        } else {
                                            let rows = entries.into_iter().map(|entry| {
                                                let best = entry.best_single_ms
                                                    .map(timer::format_time_ms)
                                                    .unwrap_or_else(|| "—".to_string());
                                                let mean = entry.mean_ms
                                                    .map(timer::format_time_ms)
                                                    .unwrap_or_else(|| "—".to_string());
                                                let ao5 = entry.ao5_ms
                                                    .map(timer::format_time_ms)
                                                    .unwrap_or_else(|| "—".to_string());
                                                let mean3 = entry.mean3_ms
                                                    .map(timer::format_time_ms)
                                                    .unwrap_or_else(|| "—".to_string());
                                                view! {
                                                    <div class="comparison-row">
                                                        <strong class="comparison-session-name">{entry.session_name}</strong>
                                                        <span><small>"試技"</small>{entry.solve_count}</span>
                                                        <span><small>"Best"</small>{best}</span>
                                                        <span><small>"Mean"</small>{mean}</span>
                                                        <span><small>"AO5"</small>{ao5}</span>
                                                        <span><small>"Mo3"</small>{mean3}</span>
                                                        <span><small>"DNF"</small>{entry.dnf_count}</span>
                                                    </div>
                                                }
                                            }).collect_view();
                                            view! {
                                                <div class="session-comparison-table">
                                                    <div class="comparison-header">
                                                        <span>"セッション"</span><span>"試技"</span><span>"Best"</span><span>"Mean"</span><span>"AO5"</span><span>"Mo3"</span><span>"DNF"</span>
                                                    </div>
                                                    {rows}
                                                </div>
                                            }.into_any()
                                        }
                                    }}
                                </section>
                                <button class="secondary-button" on:click=move |_| navigate(Page::Times)>"タイム詳細を開く"</button>
                            </section>
                        }.into_any(),

                        Page::ScrambleGenerator => view! {
                            <section class="content-page">
                                <div class="page-heading">
                                    <div><div class="eyebrow">"サイト内ツール / RUST"</div><h1>"スクランブル生成"</h1><p>"Rustで生成したスクランブルを1〜50件まとめて取得できます。"</p></div>
                                    <span class="session-pill">"RUST ENGINE"</span>
                                </div>
                                <section class="panel api-controls">
                                    <div class="section-kicker">"生成条件"</div>
                                    <div class="event-list api-events">
                                        {PUZZLES.iter().copied().map(|choice| {
                                            let selected = selected_puzzle;
                                            let select = select_puzzle;
                                            view! { <button class:chosen=move || selected.get() == choice on:click=move |_| select(choice)>{choice.label}</button> }
                                        }).collect_view()}
                                    </div>
                                    <div class="api-seed-row">
                                        <label for="batch-seed">"シード（任意）"</label>
                                        <input
                                            id="batch-seed"
                                            type="text"
                                            maxlength="128"
                                            autocomplete="off"
                                            spellcheck="false"
                                            placeholder="例: sora-practice-001"
                                            prop:value=move || batch_seed.get()
                                            on:input=move |event| set_batch_seed.set(event_target_value(&event))
                                        />
                                        <span>"同じシードなら同じ生成条件を再利用できます。空欄はランダム生成です。"</span>
                                    </div>
                                    <div class="api-form-row">
                                        <label for="batch-count">"生成数"</label>
                                        <input id="batch-count" type="number" min="1" max="50" prop:value=move || batch_count.get().to_string()
                                            on:input=move |event| {
                                                let value = event_target_value(&event).parse::<u32>().unwrap_or(1).clamp(1, 50);
                                                set_batch_count.set(value);
                                            }
                                        />
                                        <span>"1〜50件"</span>
                                        <button class="primary-button" on:click=generate_batch>"まとめて生成"</button>
                                    </div>
                                </section>
                                <section class="panel generated-panel">
                                    <div class="generated-heading">
                                        <div><div class="section-kicker">"生成結果"</div><strong>{move || format!("{} 件", batch_results.get().len())}</strong></div>
                                        <div class="generated-actions">
                                            <button class="secondary-button" disabled=move || batch_results.get().is_empty() on:click=download_batch>"TXTを保存"</button>
                                            <button class="secondary-button" disabled=move || batch_results.get().is_empty() on:click=copy_batch>"すべてコピー"</button>
                                        </div>
                                    </div>
                                    {move || {
                                        let results = batch_results.get();
                                        if results.is_empty() {
                                            view! { <div class="empty-state"><strong>"まだ生成されていません"</strong><span>"種目と件数を指定して生成してください。"</span></div> }.into_any()
                                        } else {
                                            results.iter().enumerate().map(|(index, item)| view! {
                                                {
                                                    let copy_value = item.clone();
                                                    view! {
                                                        <div class="generated-row">
                                                            <span>{format!("{:02}", index + 1)}</span>
                                                            <code>{item.clone()}</code>
                                                            <button class="generated-copy" aria-label="このスクランブルをコピー" title="コピー" on:click=move |_| {
                                                                copy_text(&copy_value);
                                                                set_status_message.set("スクランブルをコピーしました".to_string());
                                                            }>"⧉"</button>
                                                        </div>
                                                    }
                                                }
                                            }).collect_view().into_any()
                                        }
                                    }}
                                </section>
                            </section>
                        }.into_any(),

                        Page::Tools => view! {
                            <section class="content-page">
                                <div class="page-heading">
                                    <div><div class="eyebrow">"補助機能 / 練習環境"</div><h1>"ツール"</h1><p>"計測方法やデータの管理に使う機能です。"</p></div>
                                </div>
                                <div class="tool-grid">
                                    <section class="panel tool-card">
                                        <div class="tool-icon">"◷"</div><h2>"WCAインスペクション"</h2>
                                        <p>"計測前に15秒の確認時間を設けます。15秒を超えると+2、17秒以上でDNFになります。"</p>
                                        <button class="toggle" class:toggle-on=move || preferences.get().inspection_enabled
                                            aria-label="インスペクションの切り替え"
                                            on:click=move |_| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.inspection_enabled = !current.inspection_enabled)
                                        ><span></span></button>
                                    </section>
                                    <section class="panel tool-card">
                                        <div class="tool-icon">"⌘"</div><h2>"スクランブル一括生成"</h2>
                                        <p>"指定した種目のスクランブルを最大50件生成できます。サイト内のRust処理でスクランブルを生成します。"</p>
                                        <button class="secondary-button" on:click=move |_| navigate(Page::ScrambleGenerator)>"生成画面を開く"</button>
                                    </section>
                                    <section class="panel tool-card">
                                        <div class="tool-icon">"⇩"</div><h2>"履歴バックアップ"</h2>
                                        <p>"現在のSolve履歴をJSON形式に変換してクリップボードへコピーします。"</p>
                                        <div class="backup-actions"><button class="primary-button" on:click=download_backup>"JSONを保存"</button><button class="secondary-button" on:click=copy_backup>"JSONをコピー"</button></div>
                                        <input class="file-input" type="file" accept=".json,application/json" aria-label="JSONバックアップを読み込む" on:change=handle_backup_import />
                                        <div class="backup-import-divider"></div>
                                        <strong>"外部タイマーから履歴を追加"</strong>
                                        <small>"csTimerのJSONまたはTwisty TimerのCSVに対応しています。セッションを保持して追加し、既存データは置き換えません。"</small>
                                        <input class="file-input" type="file" accept=".txt,.json,.csv,application/json,text/plain,text/csv" aria-label="csTimerまたはTwisty Timerの履歴を読み込む" on:change=handle_timer_history_import />
                                        <div class="backup-import-divider"></div>
                                        <strong>"CSVから記録を追加"</strong>
                                        <small>"SoraのCSVを新しいセッションとして追加します。既存の記録は置き換えません。"</small>
                                        <input class="file-input" type="file" accept=".csv,text/csv" aria-label="Sora CSVを読み込む" on:change=handle_csv_import />
                                    </section>
                                    <section class="panel tool-card">
                                        <div class="tool-icon">"⌨"</div><h2>"キーボード操作"</h2>
                                        <div class="shortcut-row"><span>"Space"</span><strong>"400ms以上押して離すと開始 / 計測中はCtrl + Enter以外のキーで停止"</strong></div>
                                        <div class="shortcut-row"><span>"Ctrl / ⌘ + 1 / 2 / 3"</span><strong>"直近の記録をOK / +2 / DNFに設定"</strong></div>
                                        <div class="shortcut-row"><span>"Alt + ← / →"</span><strong>"スクランブル履歴を切り替え"</strong></div>
                                        <div class="shortcut-row"><span>"Ctrl / ⌘ + Enter"</span><strong>"計測中に区間タイムを記録"</strong></div>
                                    </section>
                                </div>
                            </section>
                        }.into_any(),

                        Page::TimerLayout => view! {
                            <section class="content-page timer-layout-editor-page">
                                <div class="page-heading settings-heading">
                                    <div><div class="eyebrow">"環境設定 / レイアウト編集"</div><h1>"タイマー画面の位置調整"</h1><p>"プレビュー内の要素を直接ドラッグして配置します。変更は自動保存されます。"</p></div>
                                    <button class="secondary-button" on:click=move |_| navigate(Page::Settings)>"設定に戻る"</button>
                                </div>
                                <section class="panel layout-editor-panel">
                                    <div class="layout-editor-toolbar">
                                        <div><strong>"ライブプレビュー"</strong><small>"各要素をドラッグして移動。つかんだ位置を保ったまま、ステージ内の相対位置で保存します。"</small></div>
                                        <button class="secondary-button" on:click=move |_| {
                                            let defaults = crate::preferences::TimerLayout::default().positions;
                                            set_layout_preview_positions.set(defaults.clone());
                                            update_preferences(preferences, set_preferences, set_preferences_storage_error, move |current| current.timer_layout.positions = defaults.clone());
                                        }>"配置をリセット"</button>
                                    </div>
                                    <div class="layout-preview-stage"
                                        on:pointerdown=move |event: PointerEvent| {
                                            let Some(mut target) = event.target().and_then(|target| target.dyn_into::<Element>().ok()) else { return; };
                                            let mut key = None;
                                            for _ in 0..6 {
                                                if let Some(value) = target.get_attribute("data-layout-key") { key = Some(value); break; }
                                                let Some(parent) = target.parent_element() else { break; };
                                                target = parent;
                                            }
                                            let Some(key) = key else { return; };
                                            event.prevent_default();
                                            set_selected_timer_layout_item.set(key.clone());
                                            let Some(stage) = event.current_target().and_then(|target| target.dyn_into::<Element>().ok()) else { return; };
                                            let item_bounds = target.get_bounding_client_rect();
                                            let offset_x = f64::from(event.client_x()) - (item_bounds.left() + item_bounds.width() / 2.0);
                                            let offset_y = f64::from(event.client_y()) - (item_bounds.top() + item_bounds.height() / 2.0);
                                            set_layout_preview_dragging.set(Some((key, event.pointer_id(), offset_x, offset_y)));
                                            let _ = stage.set_pointer_capture(event.pointer_id());
                                        }
                                        on:pointermove=move |event: PointerEvent| {
                                            let Some((key, pointer_id, offset_x, offset_y)) = layout_preview_dragging.get_untracked() else { return; };
                                            if pointer_id != event.pointer_id() { return; }
                                            let Some(stage) = event.current_target().and_then(|target| target.dyn_into::<Element>().ok()) else { return; };
                                            let bounds = stage.get_bounding_client_rect();
                                            if bounds.width() <= 0.0 || bounds.height() <= 0.0 { return; }
                                            let center_x = f64::from(event.client_x()) - offset_x;
                                            let center_y = f64::from(event.client_y()) - offset_y;
                                            let x = (((center_x - bounds.left()) / bounds.width()) * 100.0).round().clamp(0.0, 100.0) as u8;
                                            let y = (((center_y - bounds.top()) / bounds.height()) * 100.0).round().clamp(0.0, 100.0) as u8;
                                            set_layout_preview_positions.update(|positions| {
                                                if let Some(position) = positions.get_mut(&key) { position.x = x; position.y = y; }
                                            });
                                        }
                                        on:pointerup=move |_| {
                                            if layout_preview_dragging.get_untracked().is_some() {
                                                let positions = layout_preview_positions.get_untracked();
                                                update_preferences(preferences, set_preferences, set_preferences_storage_error, move |current| current.timer_layout.positions = positions.clone());
                                                set_layout_preview_dragging.set(None);
                                            }
                                        }
                                        on:pointercancel=move |_| {
                                            if layout_preview_dragging.get_untracked().is_some() {
                                                let positions = layout_preview_positions.get_untracked();
                                                update_preferences(preferences, set_preferences, set_preferences_storage_error, move |current| current.timer_layout.positions = positions.clone());
                                                set_layout_preview_dragging.set(None);
                                            }
                                        }
                                    >
                                        <div class="layout-preview-grid"></div>
                                        <div data-layout-key="scramble-tools" class="layout-preview-item layout-preview-scramble-tools" class:layout-preview-selected=move || selected_timer_layout_item.get() == "scramble-tools" style=move || timer_layout_preview_style(&layout_preview_positions.get(), "scramble-tools")><span class="layout-preview-label">"スクランブル履歴・操作"</span><div class="scramble-tools"><span class="scramble-index">"履歴"</span><button class="icon-button">"‹"</button><button class="icon-button">"›"</button><button class="icon-button">"⧉"</button><button class="icon-button">"↻"</button></div></div>
                                        <div data-layout-key="scramble" class="layout-preview-item layout-preview-scramble" class:layout-preview-selected=move || selected_timer_layout_item.get() == "scramble" style=move || timer_layout_preview_style(&layout_preview_positions.get(), "scramble")><span class="layout-preview-label">"スクランブル手順"</span><div class="scramble-text">{scramble}</div></div>
                                        <div data-layout-key="stats" class="layout-preview-item layout-preview-stats" class:layout-preview-selected=move || selected_timer_layout_item.get() == "stats" style=move || timer_layout_preview_style(&layout_preview_positions.get(), "stats")><span class="layout-preview-label">"統計"</span><div class="timer-side-stats"><div><span>"ao5:"</span><strong>{ao5_display}</strong></div><div><span>"ao12:"</span><strong>{ao12_display}</strong></div><div><span>"avg:"</span><strong>{mean_display}</strong></div><div><span>"pb:"</span><strong>{best_display}</strong></div></div></div>
                                        <div data-layout-key="status" class="layout-preview-item layout-preview-status" class:layout-preview-selected=move || selected_timer_layout_item.get() == "status" style=move || timer_layout_preview_style(&layout_preview_positions.get(), "status")><span class="layout-preview-label">"ステータス"</span><div class="timer-status"><span class="status-line"></span><span>{status_message}</span></div></div>
                                        <div data-layout-key="timer" class="layout-preview-item layout-preview-timer" class:layout-preview-selected=move || selected_timer_layout_item.get() == "timer" style=move || timer_layout_preview_style(&layout_preview_positions.get(), "timer")><span class="layout-preview-label">"タイマー表示"</span><div class="time-readout">{timer_display}</div></div>
                                        <div data-layout-key="penalty" class="layout-preview-item layout-preview-penalty" class:layout-preview-selected=move || selected_timer_layout_item.get() == "penalty" style=move || timer_layout_preview_style(&layout_preview_positions.get(), "penalty")><span class="layout-preview-label">"判定ボタン"</span><div class="timer-penalty-actions"><button>"OK"</button><button>"+2"</button><button>"DNF"</button></div></div>
                                        <div data-layout-key="diagram" class="layout-preview-item layout-preview-diagram" class:layout-preview-selected=move || selected_timer_layout_item.get() == "diagram" style=move || timer_layout_preview_style(&layout_preview_positions.get(), "diagram")><span class="layout-preview-label">"スクランブルプレビュー"</span><div class="scramble-diagram">{scramble_diagram}</div></div>
                                        <div data-layout-key="metronome" class="layout-preview-item layout-preview-metronome" class:layout-preview-selected=move || selected_timer_layout_item.get() == "metronome" style=move || timer_layout_preview_style(&layout_preview_positions.get(), "metronome")><span class="layout-preview-label">"メトロノーム"</span><div class="metronome-indicator"><div class="metronome-beats"><span class="active"></span><span></span><span></span><span></span></div><small>{move || format!("{} BPM", preferences.get().metronome_bpm)}</small></div></div>
                                        <div data-layout-key="splits" class="layout-preview-item layout-preview-splits" class:layout-preview-selected=move || selected_timer_layout_item.get() == "splits" style=move || timer_layout_preview_style(&layout_preview_positions.get(), "splits")><span class="layout-preview-label">"区間タイム"</span><div class="phase-split-readout">"1: 4.12 / 2: 3.98 / 3: 4.24"</div></div>
                                        <div data-layout-key="controls" class="layout-preview-item layout-preview-controls" class:layout-preview-selected=move || selected_timer_layout_item.get() == "controls" style=move || timer_layout_preview_style(&layout_preview_positions.get(), "controls")><span class="layout-preview-label">"区間記録操作"</span><div class="timer-controls"><button class="secondary-button">"区間を記録"</button></div></div>
                                    </div>
                                    <div class="layout-editor-selection"><span>"選択中: "</span><strong>{move || match selected_timer_layout_item.get().as_str() { "scramble"=>"スクランブル手順","scramble-tools"=>"スクランブル履歴・操作","stats"=>"統計","status"=>"ステータス","timer"=>"タイマー表示","penalty"=>"OK / +2 / DNF","diagram"=>"スクランブルプレビュー","metronome"=>"メトロノーム","splits"=>"区間タイム","controls"=>"区間記録操作",_=>"要素" }}</strong><small>"プレビュー上でドラッグできます。"</small></div>
                                    <div class="layout-editor-coordinates"><label>"X: "<strong>{move || layout_preview_positions.get().get(&selected_timer_layout_item.get()).map(|position| position.x).unwrap_or(50)}</strong>"%"</label><label>"Y: "<strong>{move || layout_preview_positions.get().get(&selected_timer_layout_item.get()).map(|position| position.y).unwrap_or(50)}</strong>"%"</label></div>
                                </section>
                            </section>
                        }.into_any(),

                        Page::Settings => view! {
                            <section class="content-page settings-page">
                                <div class="page-heading settings-heading">
                                    <div><div class="eyebrow">"環境設定 / カスタマイズ"</div><h1>"設定"</h1><p>"画面の配色、タイマーの背景、表示方法を調整します。"</p></div>
                                </div>
                                <section class="panel settings-card">
                                    <div class="settings-card-heading"><div class="settings-symbol">"◎"</div><div><h2>"目標タイム"</h2><p>"目標を設定すると、統計ページで進捗を確認できます。空欄で解除します。"</p></div></div>
                                    <div class="target-setting-grid">
                                        <div class="target-setting-field">
                                            <label for="target-single">"目標シングル"</label>
                                            <div class="target-input-row">
                                                <input id="target-single" class="session-name-input" type="text" inputmode="decimal" placeholder="例: 12.34" prop:value=move || target_single_input.get() on:input=move |event| set_target_single_input.set(event_target_value(&event)) />
                                                <button class="primary-button" on:click=save_single_goal>"保存"</button>
                                            </div>
                                        </div>
                                        <div class="target-setting-field">
                                            <label for="target-ao5">"目標AO5"</label>
                                            <div class="target-input-row">
                                                <input id="target-ao5" class="session-name-input" type="text" inputmode="decimal" placeholder="例: 15.00" prop:value=move || target_ao5_input.get() on:input=move |event| set_target_ao5_input.set(event_target_value(&event)) />
                                                <button class="primary-button" on:click=save_ao5_goal>"保存"</button>
                                            </div>
                                        </div>
                                    </div>
                                    <div class="daily-goal-field">
                                        <label for="daily-solve-goal">"1日の目標試技数"</label>
                                        <div class="target-input-row">
                                            <input
                                                id="daily-solve-goal"
                                                class="session-name-input"
                                                type="number"
                                                min="1"
                                                max="500"
                                                inputmode="numeric"
                                                placeholder="例: 20"
                                                prop:value=move || daily_solve_goal_input.get()
                                                on:input=move |event| set_daily_solve_goal_input.set(event_target_value(&event))
                                            />
                                            <button class="primary-button" on:click=save_daily_solve_goal>"保存"</button>
                                        </div>
                                        <small>"1〜500回を設定できます。空欄で目標を解除します。"</small>
                                    </div>
                                    <small>"タイムは秒・分:秒・時:分:秒、試技目標は1〜500回に対応します。"</small>
                                </section>

                                <section class="panel settings-card data-management-card">
                                    <div class="settings-card-heading"><div class="settings-symbol">"▣"</div><div><h2>"データ管理"</h2><p>"履歴や設定はこのブラウザーの IndexedDB に保存されます。"</p></div></div>
                                    <div class="setting-row">
                                        <div><strong>"保存内容"</strong><small>{move || format!("タイム {} 件 · セッション {} 件 · スクランブル {} 件 · アルゴリズム {} 件", solves.get().len(), preferences.get().sessions.len(), preferences.get().saved_scrambles.len(), preferences.get().saved_algorithms.len())}</small></div>
                                    </div>
                                    <div class="setting-row">
                                        <div><strong>"バックアップ"</strong><small>"履歴・セッション・設定・RGB配色・アルゴリズムをJSONへ保存します。背景画像は含みません。"</small></div>
                                        <button class="secondary-button" on:click=download_backup>"JSONを書き出す"</button>
                                        <label class="secondary-button backup-import-control">
                                            "JSONを復元"
                                            <input class="visually-hidden-file-input" type="file" accept=".json,application/json" on:change=handle_backup_import />
                                        </label>
                                    </div>
                                    <div class="setting-row">
                                        <div><strong>"sora保存データの概算容量"</strong><small>{move || match storage_usage.get() {
                                            Some((usage, quota)) if quota > 0 => format!("soraデータ {} / ブラウザーの保存枠 {}", format_bytes(usage), format_bytes(quota)),
                                            Some((usage, _)) => format!("soraデータ {}", format_bytes(usage)),
                                            None => "このブラウザーでは容量情報を取得できません".to_string(),
                                        }}</small></div>
                                        <button class="secondary-button" on:click=refresh_storage_usage>"更新"</button>
                                    </div>
                                    <div class="setting-row">
                                        <div><strong>"タイム履歴を削除"</strong><small>"試技履歴だけを削除します。配色・設定・アルゴリズムは残ります。"</small></div>
                                        <button class="secondary-button" disabled=move || solves.get().is_empty() on:click=clear_solve_history>"履歴を削除"</button>
                                    </div>
                                    <div class="setting-row">
                                        <div><strong>"すべての保存データを削除"</strong><small>"履歴・設定・保存スクランブル・アルゴリズムを削除して初期状態に戻します。"</small></div>
                                        <button class="danger-button" on:click=clear_all_local_data>"全データを削除"</button>
                                    </div>
                                    <small class="algorithm-hint">"削除前にJSONバックアップを保存してください。背景画像はJSONバックアップに含まれません。"</small>
                                </section>

                                <section class="panel settings-card">
                                    <div class="settings-card-heading"><div class="settings-symbol">"◐"</div><div><h2>"配色"</h2><p>"各色を個別に変更できます。初期値は白と黒です。"</p></div></div>
                                    <div class="palette-presets">
                                        <button on:click=move |_| apply_color_preset("light")>"白黒"</button>
                                        <button on:click=move |_| apply_color_preset("dark")>"ダーク"</button>
                                        <button on:click=move |_| apply_color_preset("ocean")>"オーシャン"</button>
                                        <button on:click=move |_| apply_color_preset("violet")>"バイオレット"</button>
                                        <button on:click=move |_| apply_color_preset("midnight")>"ミッドナイト"</button>
                                        <button on:click=move |_| apply_color_preset("forest")>"フォレスト"</button>
                                        <button on:click=move |_| apply_color_preset("rose")>"ローズ"</button>
                                        <button on:click=move |_| apply_color_preset("amber")>"アンバー"</button>
                                        <button on:click=move |_| apply_color_preset("graphite")>"グラファイト"</button>
                                        <button on:click=move |_| apply_color_preset("mint")>"ミント"</button>
                                        <button on:click=move |_| apply_color_preset("sand")>"サンド"</button>
                                    </div>
                                    <div class="color-grid">
                                        <label class="color-control"><span>"背景"</span><input type="color" prop:value=move || preferences.get().background_color on:input=move |event| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.background_color = event_target_value(&event)) /></label>
                                        <label class="color-control"><span>"パネル"</span><input type="color" prop:value=move || preferences.get().surface_color on:input=move |event| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.surface_color = event_target_value(&event)) /></label>
                                        <label class="color-control"><span>"文字"</span><input type="color" prop:value=move || preferences.get().text_color on:input=move |event| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.text_color = event_target_value(&event)) /></label>
                                        <label class="color-control"><span>"補助文字"</span><input type="color" prop:value=move || preferences.get().muted_color on:input=move |event| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.muted_color = event_target_value(&event)) /></label>
                                        <label class="color-control"><span>"アクセント"</span><input type="color" prop:value=move || preferences.get().accent_color on:input=move |event| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.accent_color = event_target_value(&event)) /></label>
                                        <label class="color-control"><span>"境界線"</span><input type="color" prop:value=move || preferences.get().border_color on:input=move |event| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.border_color = event_target_value(&event)) /></label>
                                        <label class="color-control"><span>"タイマー文字"</span><input type="color" prop:value=move || preferences.get().timer_color on:input=move |event| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.timer_color = event_target_value(&event)) /></label>
                                        <label class="color-control"><span>"スクランブル文字"</span><input type="color" prop:value=move || preferences.get().scramble_color on:input=move |event| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.scramble_color = event_target_value(&event)) /></label>
                                        <label class="color-control"><span>"タイマーパネル"</span><input type="color" prop:value=move || preferences.get().timer_surface_color on:input=move |event| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.timer_surface_color = event_target_value(&event)) /></label>
                                        <label class="color-control"><span>"ボタン背景"</span><input type="color" prop:value=move || preferences.get().button_color on:input=move |event| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.button_color = event_target_value(&event)) /></label>
                                        <label class="color-control"><span>"ボタン文字"</span><input type="color" prop:value=move || preferences.get().button_text_color on:input=move |event| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.button_text_color = event_target_value(&event)) /></label>
                                        <label class="color-control"><span>"選択項目"</span><input type="color" prop:value=move || preferences.get().selection_color on:input=move |event| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.selection_color = event_target_value(&event)) /></label>
                                        <label class="color-control"><span>"成功表示"</span><input type="color" prop:value=move || preferences.get().success_color on:input=move |event| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.success_color = event_target_value(&event)) /></label>
                                        <label class="color-control"><span>"警告表示"</span><input type="color" prop:value=move || preferences.get().warning_color on:input=move |event| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.warning_color = event_target_value(&event)) /></label>
                                        <label class="color-control"><span>"エラー表示"</span><input type="color" prop:value=move || preferences.get().danger_color on:input=move |event| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.danger_color = event_target_value(&event)) /></label>
                                    </div>
                                    <div class="settings-card-footer"><button class="secondary-button" on:click=move |_| apply_color_preset("light")>"白黒の初期配色に戻す"</button></div>
                                </section>

                                <section class="panel settings-card">
                                    <div class="settings-card-heading"><div class="settings-symbol">"▧"</div><div><h2>"タイマー背景画像"</h2><p>"選択した画像はこのブラウザー内に保存され、タイマー画面の背景に表示されます。"</p></div></div>
                                    <div class="setting-row">
                                        <div><strong>"画像ファイル"</strong><small>"端末内の2MB以下の画像を選択します。"</small></div>
                                        <input class="file-input" type="file" accept="image/*" on:change=handle_image_upload />
                                        <button class="secondary-button" disabled=move || preferences.get().timer_background.is_none() on:click=move |_| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.timer_background = None)>"背景画像を削除"</button>
                                    </div>
                                    <div class="setting-row">
                                        <div><strong>"画像の向き"</strong><small>"縦向き・横向きの画像に合わせて表示方法を切り替えます。"</small></div>
                                        <select class="select-input" prop:value=move || preferences.get().image_orientation
                                            on:change=move |event| {
                                                let orientation = event_target_value(&event);
                                                update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.image_orientation = orientation);
                                            }
                                        >
                                            <option value="landscape">"横向き"</option>
                                            <option value="portrait">"縦向き"</option>
                                        </select>
                                    </div>
                                    <div class="setting-row">
                                        <div><strong>"背景画像"</strong><small>{move || if preferences.get().timer_background.is_some() { "画像を設定しています。" } else { "画像はまだ設定されていません。" }}</small></div>
                                        <button class="secondary-button" disabled=move || preferences.get().timer_background.is_none()
                                            on:click=move |_| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.timer_background = None)
                                        >"画像を削除"</button>
                                    </div>
                                </section>

                                <section class="panel settings-card timer-layout-settings">
                                    <div class="settings-card-heading"><div class="settings-symbol">"↗"</div><div><h2>"タイマー画面レイアウト"</h2><p>"プレビューを直接ドラッグして、各要素の位置を自由に調整できます。"</p></div></div>
                                    <div class="settings-card-footer"><button class="primary-button" on:click=move |_| navigate(Page::TimerLayout)>"レイアウト編集を開く"</button></div>
                                </section>

                                <section class="panel settings-card">
                                    <div class="settings-card-heading"><div class="settings-symbol">"Aa"</div><div><h2>"フォント"</h2><p>"画面全体・タイマー・見出しのフォントを個別に変更できます。選択内容はこのブラウザーに保存されます。"</p></div></div>
                                    <div class="setting-row">
                                        <div><strong>"基本フォント"</strong><small>"メニュー、説明文、設定項目などに使用します。"</small></div>
                                        <select class="select-input" aria-label="基本フォント"
                                            prop:value=move || preferences.get().ui_font
                                            on:change=move |event| {
                                                let value = event_target_value(&event);
                                                if matches!(value.as_str(), "Google Sans" | "Roboto Mono" | "Oswald" | "Arial" | "Helvetica" | "Verdana" | "Tahoma" | "Trebuchet MS" | "Georgia" | "Times New Roman" | "Garamond" | "Palatino Linotype" | "Courier New" | "Consolas" | "Menlo" | "Monaco" | "SF Pro Display" | "Segoe UI" | "Calibri" | "Candara" | "Bahnschrift" | "Impact" | "Century Gothic" | "Yu Gothic" | "Meiryo" | "Hiragino Kaku Gothic ProN" | "Noto Sans JP" | "Noto Serif JP" | "BIZ UDPGothic" | "MS Gothic" | "MS Mincho") {
                                                    update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.ui_font = value);
                                                }
                                            }
                                        >
                                            <option value="Google Sans">"Google Sans"</option>
                                            <option value="Roboto Mono">"Roboto Mono"</option>
                                            <option value="Oswald">"Oswald"</option>
                                            <option value="Arial">"Arial"</option>
                                            <option value="Helvetica">"Helvetica"</option>
                                            <option value="Verdana">"Verdana"</option>
                                            <option value="Tahoma">"Tahoma"</option>
                                            <option value="Trebuchet MS">"Trebuchet MS"</option>
                                            <option value="Georgia">"Georgia"</option>
                                            <option value="Times New Roman">"Times New Roman"</option>
                                            <option value="Garamond">"Garamond"</option>
                                            <option value="Palatino Linotype">"Palatino Linotype"</option>
                                            <option value="Courier New">"Courier New"</option>
                                            <option value="Consolas">"Consolas"</option>
                                            <option value="Menlo">"Menlo"</option>
                                            <option value="Monaco">"Monaco"</option>
                                            <option value="SF Pro Display">"SF Pro Display"</option>
                                            <option value="Segoe UI">"Segoe UI"</option>
                                            <option value="Calibri">"Calibri"</option>
                                            <option value="Candara">"Candara"</option>
                                            <option value="Bahnschrift">"Bahnschrift"</option>
                                            <option value="Impact">"Impact"</option>
                                            <option value="Century Gothic">"Century Gothic"</option>
                                            <option value="Yu Gothic">"Yu Gothic"</option>
                                            <option value="Meiryo">"Meiryo"</option>
                                            <option value="Hiragino Kaku Gothic ProN">"Hiragino Kaku Gothic ProN"</option>
                                            <option value="Noto Sans JP">"Noto Sans JP"</option>
                                            <option value="Noto Serif JP">"Noto Serif JP"</option>
                                            <option value="BIZ UDPGothic">"BIZ UDPGothic"</option>
                                            <option value="MS Gothic">"MS Gothic"</option>
                                            <option value="MS Mincho">"MS Mincho"</option>
                                        </select>
                                    </div>
                                    <div class="setting-row">
                                        <div><strong>"タイマーフォント"</strong><small>"タイム、数値、スクランブルなどに使用します。"</small></div>
                                        <select class="select-input" aria-label="タイマーフォント"
                                            prop:value=move || preferences.get().timer_font
                                            on:change=move |event| {
                                                let value = event_target_value(&event);
                                                if matches!(value.as_str(), "Google Sans" | "Roboto Mono" | "Oswald" | "Arial" | "Helvetica" | "Verdana" | "Tahoma" | "Trebuchet MS" | "Georgia" | "Times New Roman" | "Garamond" | "Palatino Linotype" | "Courier New" | "Consolas" | "Menlo" | "Monaco" | "SF Pro Display" | "Segoe UI" | "Calibri" | "Candara" | "Bahnschrift" | "Impact" | "Century Gothic" | "Yu Gothic" | "Meiryo" | "Hiragino Kaku Gothic ProN" | "Noto Sans JP" | "Noto Serif JP" | "BIZ UDPGothic" | "MS Gothic" | "MS Mincho") {
                                                    update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.timer_font = value);
                                                }
                                            }
                                        >
                                            <option value="Google Sans">"Google Sans"</option>
                                            <option value="Roboto Mono">"Roboto Mono"</option>
                                            <option value="Oswald">"Oswald"</option>
                                            <option value="Arial">"Arial"</option>
                                            <option value="Helvetica">"Helvetica"</option>
                                            <option value="Verdana">"Verdana"</option>
                                            <option value="Tahoma">"Tahoma"</option>
                                            <option value="Trebuchet MS">"Trebuchet MS"</option>
                                            <option value="Georgia">"Georgia"</option>
                                            <option value="Times New Roman">"Times New Roman"</option>
                                            <option value="Garamond">"Garamond"</option>
                                            <option value="Palatino Linotype">"Palatino Linotype"</option>
                                            <option value="Courier New">"Courier New"</option>
                                            <option value="Consolas">"Consolas"</option>
                                            <option value="Menlo">"Menlo"</option>
                                            <option value="Monaco">"Monaco"</option>
                                            <option value="SF Pro Display">"SF Pro Display"</option>
                                            <option value="Segoe UI">"Segoe UI"</option>
                                            <option value="Calibri">"Calibri"</option>
                                            <option value="Candara">"Candara"</option>
                                            <option value="Bahnschrift">"Bahnschrift"</option>
                                            <option value="Impact">"Impact"</option>
                                            <option value="Century Gothic">"Century Gothic"</option>
                                            <option value="Yu Gothic">"Yu Gothic"</option>
                                            <option value="Meiryo">"Meiryo"</option>
                                            <option value="Hiragino Kaku Gothic ProN">"Hiragino Kaku Gothic ProN"</option>
                                            <option value="Noto Sans JP">"Noto Sans JP"</option>
                                            <option value="Noto Serif JP">"Noto Serif JP"</option>
                                            <option value="BIZ UDPGothic">"BIZ UDPGothic"</option>
                                            <option value="MS Gothic">"MS Gothic"</option>
                                            <option value="MS Mincho">"MS Mincho"</option>
                                        </select>
                                    </div>
                                    <div class="setting-row scramble-font-size-setting">
                                        <div>
                                            <strong>"スクランブルの文字サイズ"</strong>
                                            <small>"スクランブル手順の文字サイズをピクセル単位で指定します。"</small>
                                        </div>
                                        <div class="scramble-font-size-control">
                                            <button
                                                class="setting-stepper-button"
                                                type="button"
                                                aria-label="スクランブル文字サイズを1px小さくする"
                                                title="1 px 小さくする"
                                                on:click=move |_| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.scramble_font_size_px = current.scramble_font_size_px.saturating_sub(1).max(12))
                                            >"−"</button>
                                            <label class="scramble-font-size-input-wrap">
                                                <input
                                                    class="scramble-font-size-input"
                                                    type="number"
                                                    min="12"
                                                    max="200"
                                                    step="1"
                                                    inputmode="numeric"
                                                    aria-label="スクランブルの文字サイズ（px）"
                                                    prop:value=move || preferences.get().scramble_font_size_px.to_string()
                                                    on:change=move |event| {
                                                        if let Ok(value) = event_target_value(&event).trim().parse::<u16>() {
                                                            let value = value.clamp(12, 200);
                                                            update_preferences(preferences, set_preferences, set_preferences_storage_error, move |current| current.scramble_font_size_px = value);
                                                        }
                                                    }
                                                />
                                                <span>"px"</span>
                                            </label>
                                            <button
                                                class="setting-stepper-button"
                                                type="button"
                                                aria-label="スクランブル文字サイズを1px大きくする"
                                                title="1 px 大きくする"
                                                on:click=move |_| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.scramble_font_size_px = current.scramble_font_size_px.saturating_add(1).min(200))
                                            >"+"</button>
                                        </div>
                                    </div>
                                    <div class="setting-row">
                                        <div><strong>"見出しフォント"</strong><small>"ページタイトルや各カードの見出しに使用します。"</small></div>
                                        <select class="select-input" aria-label="見出しフォント"
                                            prop:value=move || preferences.get().heading_font
                                            on:change=move |event| {
                                                let value = event_target_value(&event);
                                                if matches!(value.as_str(), "Google Sans" | "Roboto Mono" | "Oswald" | "Arial" | "Helvetica" | "Verdana" | "Tahoma" | "Trebuchet MS" | "Georgia" | "Times New Roman" | "Garamond" | "Palatino Linotype" | "Courier New" | "Consolas" | "Menlo" | "Monaco" | "SF Pro Display" | "Segoe UI" | "Calibri" | "Candara" | "Bahnschrift" | "Impact" | "Century Gothic" | "Yu Gothic" | "Meiryo" | "Hiragino Kaku Gothic ProN" | "Noto Sans JP" | "Noto Serif JP" | "BIZ UDPGothic" | "MS Gothic" | "MS Mincho") {
                                                    update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.heading_font = value);
                                                }
                                            }
                                        >
                                            <option value="Google Sans">"Google Sans"</option>
                                            <option value="Roboto Mono">"Roboto Mono"</option>
                                            <option value="Oswald">"Oswald"</option>
                                            <option value="Arial">"Arial"</option>
                                            <option value="Helvetica">"Helvetica"</option>
                                            <option value="Verdana">"Verdana"</option>
                                            <option value="Tahoma">"Tahoma"</option>
                                            <option value="Trebuchet MS">"Trebuchet MS"</option>
                                            <option value="Georgia">"Georgia"</option>
                                            <option value="Times New Roman">"Times New Roman"</option>
                                            <option value="Garamond">"Garamond"</option>
                                            <option value="Palatino Linotype">"Palatino Linotype"</option>
                                            <option value="Courier New">"Courier New"</option>
                                            <option value="Consolas">"Consolas"</option>
                                            <option value="Menlo">"Menlo"</option>
                                            <option value="Monaco">"Monaco"</option>
                                            <option value="SF Pro Display">"SF Pro Display"</option>
                                            <option value="Segoe UI">"Segoe UI"</option>
                                            <option value="Calibri">"Calibri"</option>
                                            <option value="Candara">"Candara"</option>
                                            <option value="Bahnschrift">"Bahnschrift"</option>
                                            <option value="Impact">"Impact"</option>
                                            <option value="Century Gothic">"Century Gothic"</option>
                                            <option value="Yu Gothic">"Yu Gothic"</option>
                                            <option value="Meiryo">"Meiryo"</option>
                                            <option value="Hiragino Kaku Gothic ProN">"Hiragino Kaku Gothic ProN"</option>
                                            <option value="Noto Sans JP">"Noto Sans JP"</option>
                                            <option value="Noto Serif JP">"Noto Serif JP"</option>
                                            <option value="BIZ UDPGothic">"BIZ UDPGothic"</option>
                                            <option value="MS Gothic">"MS Gothic"</option>
                                            <option value="MS Mincho">"MS Mincho"</option>
                                        </select>
                                    </div>
                                </section>

                                <section class="panel settings-card">
                                    <div class="settings-card-heading"><div class="settings-symbol">"▤"</div><div><h2>"表示"</h2><p>"情報の密度を調整します。"</p></div></div>
                                    <div class="setting-row">
                                        <div><strong>"コンパクト表示"</strong><small>"タイム一覧や補助パネルの余白を小さくします。"</small></div>
                                        <button class="toggle" class:toggle-on=move || preferences.get().compact_mode aria-label="コンパクト表示の切り替え"
                                            on:click=move |_| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.compact_mode = !current.compact_mode)
                                        ><span></span></button>
                                    </div>
                                    <div class="setting-row">
                                        <div><strong>"インスペクション"</strong><small>"WCA形式の15秒インスペクションを有効にします。"</small></div>
                                        <button class="toggle" class:toggle-on=move || preferences.get().inspection_enabled aria-label="インスペクションの切り替え"
                                            on:click=move |_| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.inspection_enabled = !current.inspection_enabled)
                                        ><span></span></button>
                                    </div>
                                    <div class="setting-row">
                                        <div><strong>"インスペクション振動"</strong><small>"対応端末では8秒・12秒経過時に短く振動します。"</small></div>
                                        <button class="toggle" class:toggle-on=move || preferences.get().inspection_vibration_enabled aria-label="インスペクション振動の切り替え"
                                            on:click=move |_| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.inspection_vibration_enabled = !current.inspection_vibration_enabled)
                                        ><span></span></button>
                                    </div>
                                    <div class="setting-row">
                                        <div><strong>"メトロノーム振動"</strong><small>"計測中に設定したテンポで振動します。4拍ごとに少し強く通知します。"</small></div>
                                        <button class="toggle" class:toggle-on=move || preferences.get().metronome_vibration_enabled aria-label="メトロノーム振動の切り替え"
                                            on:click=move |_| update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.metronome_vibration_enabled = !current.metronome_vibration_enabled)
                                        ><span></span></button>
                                    </div>
                                    <div class="setting-row">
                                        <div><strong>"メトロノームのテンポ"</strong><small>"1分あたりの拍数（BPM）を選択します。"</small></div>
                                        <select
                                            class="select-input metronome-bpm-select"
                                            aria-label="メトロノームのBPM"
                                            prop:value=move || preferences.get().metronome_bpm.to_string()
                                            on:change=move |event| {
                                                match event_target_value(&event).parse::<u16>() {
                                                    Ok(bpm) if (30..=240).contains(&bpm) => {
                                                        update_preferences(preferences, set_preferences, set_preferences_storage_error, |current| current.metronome_bpm = bpm);
                                                    }
                                                    _ => set_status_message.set("BPMは30〜240の範囲で設定してください".to_string()),
                                                }
                                            }
                                        >
                                            <option value="60">"60 BPM"</option>
                                            <option value="80">"80 BPM"</option>
                                            <option value="90">"90 BPM"</option>
                                            <option value="100">"100 BPM"</option>
                                            <option value="110">"110 BPM"</option>
                                            <option value="120">"120 BPM"</option>
                                            <option value="130">"130 BPM"</option>
                                            <option value="140">"140 BPM"</option>
                                            <option value="150">"150 BPM"</option>
                                            <option value="160">"160 BPM"</option>
                                            <option value="180">"180 BPM"</option>
                                            <option value="200">"200 BPM"</option>
                                        </select>
                                    </div>
                                </section>
                                <div class="settings-version">
                                    <small>"sora"</small>
                                    <span>{env!("CARGO_PKG_VERSION").trim_end_matches(".0")}</span>
                                </div>
                                <div class="settings-legal-link"><a href="/terms.html" target="_blank" rel="noopener noreferrer">"利用規約"</a></div>
                            </section>

                            <div
                                class="preview-widget"
                                class:preview-large=move || preview_large.get()
                                style=preview_style
                                on:pointerdown=move |event: PointerEvent| {
                                    let Some(target) = event.current_target().and_then(|target| target.dyn_into::<Element>().ok()) else { return; };
                                    let bounds = target.get_bounding_client_rect();
                                    set_preview_drag.set(Some((
                                        event.pointer_id(),
                                        event.client_x() - bounds.left() as i32,
                                        event.client_y() - bounds.top() as i32,
                                        bounds.width(),
                                        bounds.height(),
                                    )));
                                    let _ = target.set_pointer_capture(event.pointer_id());
                                }
                                on:pointermove=move |event: PointerEvent| {
                                    let Some((pointer_id, offset_x, offset_y, widget_width, widget_height)) = preview_drag.get_untracked() else { return; };
                                    if pointer_id != event.pointer_id() { return; }
                                    let mut left = event.client_x() - offset_x;
                                    let mut top = event.client_y() - offset_y;
                                    if let Some(window) = web_sys::window() {
                                        let viewport_width = window.inner_width().ok().and_then(|value| value.as_f64()).unwrap_or(720.0) as i32;
                                        let viewport_height = window.inner_height().ok().and_then(|value| value.as_f64()).unwrap_or(900.0) as i32;
                                        left = left.clamp(0, (viewport_width - widget_width as i32).max(0));
                                        top = top.clamp(56, (viewport_height - widget_height as i32).max(56));
                                    }
                                    set_preview_position.set(Some((left, top)));
                                }
                                on:pointerup=move |_| set_preview_drag.set(None)
                                on:pointercancel=move |_| set_preview_drag.set(None)
                                on:dblclick=move |_| set_preview_large.update(|large| *large = !*large)
                            >
                                <div class="preview-window">
                                    <div class="preview-top"><span>"sora"</span><span>"◷"</span></div>
                                    <div class="preview-scramble">{move || scramble.get()}</div>
                                    <div class="preview-time">{timer_display}</div>
                                    <div class="preview-bottom">"タイマー表示プレビュー"</div>
                                </div>
                            </div>
                        }.into_any(),
                    }}
                </div>
                <nav
                    class="mobile-bottom-nav"
                    class:mobile-nav-glass-moving=move || !mobile_nav_pressed.get().is_empty()
                    aria-label="スマホ版ページ"
                    style=move || {
                        let drag_target = mobile_nav_drag_target.get();
                        let index = if !drag_target.is_empty() {
                            match drag_target.as_str() {
                                "timer" => 0,
                                "status" => 1,
                                "practice" => 2,
                                "tools" => 3,
                                "settings" => 4,
                                _ => 0,
                            }
                        } else {
                            match active_page.get() {
                                Page::Timer => 0,
                                Page::Times | Page::Sessions | Page::Statistics => 1,
                                Page::ScrambleInput | Page::ScrambleLibrary | Page::AlgorithmTrainer => 2,
                                Page::ScrambleGenerator | Page::Tools => 3,
                                Page::Settings | Page::TimerLayout => 4,
                            }
                        };
                        let left = match index {
                            0 => "0%",
                            1 => "20%",
                            2 => "40%",
                            3 => "60%",
                            _ => "80%",
                        };
                        format!("--mobile-nav-indicator-left:{left};")
                    }
                    on:pointerdown=move |event: PointerEvent| {
                        if !event.is_primary() || mobile_nav_pointer_id.get_untracked().is_some() {
                            return;
                        }
                        let Some(key) = mobile_nav_key_from_event(&event) else {
                            return;
                        };
                        if let Some(element) = event.current_target().and_then(|target| target.dyn_into::<Element>().ok()) {
                            let _ = element.set_pointer_capture(event.pointer_id());
                        }
                        set_mobile_nav_pointer_id.set(Some(event.pointer_id()));
                        set_mobile_nav_pressed.set(key.clone());
                        set_mobile_nav_drag_target.set(key);
                    }
                    on:pointermove=move |event: PointerEvent| {
                        if mobile_nav_pointer_id.get_untracked() != Some(event.pointer_id()) {
                            return;
                        }
                        if let Some(key) = mobile_nav_key_at_point(&event) {
                            set_mobile_nav_drag_target.set(key);
                        }
                    }
                    on:pointerup=move |event: PointerEvent| {
                        if mobile_nav_pointer_id.get_untracked() != Some(event.pointer_id()) {
                            return;
                        }
                        if let Some(key) = mobile_nav_key_at_point(&event) {
                            set_mobile_nav_drag_target.set(key);
                        }
                        let target = mobile_nav_drag_target.get_untracked();
                        let page = match target.as_str() {
                            "timer" => Some(Page::Timer),
                            "status" => Some(Page::Statistics),
                            "practice" => Some(Page::AlgorithmTrainer),
                            "tools" => Some(Page::Tools),
                            "settings" => Some(Page::Settings),
                            _ => None,
                        };
                        if let Some(page) = page {
                            navigate(page);
                        }
                        set_mobile_nav_pointer_id.set(None);
                        set_mobile_nav_pressed.set(String::new());
                        set_mobile_nav_drag_target.set(String::new());
                    }
                    on:pointercancel=move |event: PointerEvent| {
                        if mobile_nav_pointer_id.get_untracked() != Some(event.pointer_id()) {
                            return;
                        }
                        set_mobile_nav_pointer_id.set(None);
                        set_mobile_nav_pressed.set(String::new());
                        set_mobile_nav_drag_target.set(String::new());
                    }
                    on:lostpointercapture=move |event: PointerEvent| {
                        if mobile_nav_pointer_id.get_untracked() != Some(event.pointer_id()) {
                            return;
                        }
                        set_mobile_nav_pointer_id.set(None);
                        set_mobile_nav_pressed.set(String::new());
                        set_mobile_nav_drag_target.set(String::new());
                    }
                    on:contextmenu=move |event: MouseEvent| event.prevent_default()
                >
                    <LiquidGlassCanvas />
                    <span class="mobile-nav-indicator" aria-hidden="true"></span>
                    <button
                        class="mobile-nav-item"
                        data-nav-key="timer"
                        class:mobile-nav-active=move || active_page.get() == Page::Timer
                        class:mobile-nav-pressed=move || mobile_nav_pressed.get() == "timer"
                        class:mobile-nav-preview=move || !mobile_nav_pressed.get().is_empty() && mobile_nav_drag_target.get() == "timer"
                        aria-label="Timer"
                        title="Timer"
                        on:click=move |_| navigate(Page::Timer)
                    >
                        <span class="mobile-nav-icon"><MobileTabIcon name="timer"/></span>
                        <span class="mobile-nav-label">"Timer"</span>
                    </button>
                    <button
                        class="mobile-nav-item"
                        data-nav-key="status"
                        class:mobile-nav-active=move || matches!(active_page.get(), Page::Times | Page::Sessions | Page::Statistics)
                        class:mobile-nav-pressed=move || mobile_nav_pressed.get() == "status"
                        class:mobile-nav-preview=move || !mobile_nav_pressed.get().is_empty() && mobile_nav_drag_target.get() == "status"
                        aria-label="Status"
                        title="Status"
                        on:click=move |_| navigate(Page::Statistics)
                    >
                        <span class="mobile-nav-icon"><MobileTabIcon name="status"/></span>
                        <span class="mobile-nav-label">"Status"</span>
                    </button>
                    <button
                        class="mobile-nav-item"
                        data-nav-key="practice"
                        class:mobile-nav-active=move || matches!(active_page.get(), Page::ScrambleInput | Page::ScrambleLibrary | Page::AlgorithmTrainer)
                        class:mobile-nav-pressed=move || mobile_nav_pressed.get() == "practice"
                        class:mobile-nav-preview=move || !mobile_nav_pressed.get().is_empty() && mobile_nav_drag_target.get() == "practice"
                        aria-label="Practice"
                        title="Practice"
                        on:click=move |_| navigate(Page::AlgorithmTrainer)
                    >
                        <span class="mobile-nav-icon"><MobileTabIcon name="practice"/></span>
                        <span class="mobile-nav-label">"Practice"</span>
                    </button>
                    <button
                        class="mobile-nav-item"
                        data-nav-key="tools"
                        class:mobile-nav-active=move || matches!(active_page.get(), Page::ScrambleGenerator | Page::Tools)
                        class:mobile-nav-pressed=move || mobile_nav_pressed.get() == "tools"
                        class:mobile-nav-preview=move || !mobile_nav_pressed.get().is_empty() && mobile_nav_drag_target.get() == "tools"
                        aria-label="Tools"
                        title="Tools"
                        on:click=move |_| navigate(Page::Tools)
                    >
                        <span class="mobile-nav-icon"><MobileTabIcon name="tools"/></span>
                        <span class="mobile-nav-label">"Tools"</span>
                    </button>
                    <button
                        class="mobile-nav-item"
                        data-nav-key="settings"
                        class:mobile-nav-active=move || matches!(active_page.get(), Page::Settings | Page::TimerLayout)
                        class:mobile-nav-pressed=move || mobile_nav_pressed.get() == "settings"
                        class:mobile-nav-preview=move || !mobile_nav_pressed.get().is_empty() && mobile_nav_drag_target.get() == "settings"
                        aria-label="Settings"
                        title="Settings"
                        on:click=move |_| navigate(Page::Settings)
                    >
                        <span class="mobile-nav-icon"><MobileTabIcon name="settings"/></span>
                        <span class="mobile-nav-label">"Settings"</span>
                    </button>
                </nav>
            </section>
        </main>
    }
}
