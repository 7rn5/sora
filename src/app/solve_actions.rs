use super::helpers::{browser_now, wall_clock_ms, MAX_TIMER_PHASES};
use crate::models::{Penalty, Solve};
use crate::preferences::Preferences;
use crate::timer::{self, TimerPhase};
use crate::{stats, storage};
use leptos::prelude::*;

pub(super) fn save_snapshot(
    solves: Vec<Solve>,
    set_solve_storage_error: WriteSignal<Option<String>>,
) {
    wasm_bindgen_futures::spawn_local(async move {
        match storage::save_solves(solves).await {
            Ok(()) => set_solve_storage_error.set(None),
            Err(error) => {
                web_sys::console::error_1(&format!("sora: {error}").into());
                set_solve_storage_error.set(Some(format!("保存に失敗しました: {error}")));
            }
        }
    });
}

pub(super) fn persist_preferences(
    preferences: &Preferences,
    set_preferences_storage_error: WriteSignal<Option<String>>,
) {
    let snapshot = preferences.clone();
    wasm_bindgen_futures::spawn_local(async move {
        match storage::save_preferences(&snapshot).await {
            Ok(()) => set_preferences_storage_error.set(None),
            Err(error) => {
                web_sys::console::error_1(&format!("sora: {error}").into());
                set_preferences_storage_error
                    .set(Some(format!("設定の保存に失敗しました: {error}")));
            }
        }
    });
}

pub(super) fn update_preferences(
    current: ReadSignal<Preferences>,
    set_current: WriteSignal<Preferences>,
    set_preferences_storage_error: WriteSignal<Option<String>>,
    update: impl FnOnce(&mut Preferences),
) {
    let mut preferences = current.get_untracked();
    update(&mut preferences);
    set_current.set(preferences.clone());
    persist_preferences(&preferences, set_preferences_storage_error);
}

pub(super) fn update_solve_penalty(
    solves: ReadSignal<Vec<Solve>>,
    set_solves: WriteSignal<Vec<Solve>>,
    set_solve_storage_error: WriteSignal<Option<String>>,
    solve_id: u64,
    penalty: Penalty,
) {
    let mut entries = solves.get_untracked();
    if let Some(solve) = entries.iter_mut().find(|solve| solve.id == solve_id) {
        solve.penalty = penalty;
        set_solves.set(entries.clone());
        save_snapshot(entries, set_solve_storage_error);
    }
}

pub(super) fn delete_solve(
    solves: ReadSignal<Vec<Solve>>,
    set_solves: WriteSignal<Vec<Solve>>,
    set_solve_storage_error: WriteSignal<Option<String>>,
    solve_id: u64,
) -> Option<Solve> {
    let mut entries = solves.get_untracked();
    let index = entries.iter().position(|solve| solve.id == solve_id)?;
    let deleted = entries.remove(index);
    set_solves.set(entries.clone());
    save_snapshot(entries, set_solve_storage_error);
    Some(deleted)
}

pub(super) fn update_solve_comment(
    solves: ReadSignal<Vec<Solve>>,
    set_solves: WriteSignal<Vec<Solve>>,
    set_solve_storage_error: WriteSignal<Option<String>>,
    solve_id: u64,
    comment: String,
) {
    let mut entries = solves.get_untracked();
    if let Some(solve) = entries.iter_mut().find(|solve| solve.id == solve_id) {
        solve.comment = comment.trim().chars().take(120).collect();
        set_solves.set(entries.clone());
        save_snapshot(entries, set_solve_storage_error);
    }
}

pub(super) fn update_solve_time(
    solves: ReadSignal<Vec<Solve>>,
    set_solves: WriteSignal<Vec<Solve>>,
    set_solve_storage_error: WriteSignal<Option<String>>,
    solve_id: u64,
    duration_ms: u64,
) -> bool {
    if duration_ms == 0 {
        return false;
    }
    let mut entries = solves.get_untracked();
    let Some(solve) = entries.iter_mut().find(|solve| solve.id == solve_id) else {
        return false;
    };
    solve.time_ms = duration_ms;
    if solve.split_times_ms.last().is_some_and(|split| *split >= duration_ms) {
        solve.split_times_ms.clear();
    }
    set_solves.set(entries.clone());
    save_snapshot(entries, set_solve_storage_error);
    true
}

pub(super) fn append_solve(
    solves: ReadSignal<Vec<Solve>>,
    set_solves: WriteSignal<Vec<Solve>>,
    set_solve_storage_error: WriteSignal<Option<String>>,
    duration_ms: u64,
    scramble: String,
    puzzle_key: String,
    session_id: String,
    penalty: Penalty,
    split_times_ms: Vec<u64>,
) -> bool {
    if duration_ms == 0 && penalty != Penalty::Dnf {
        return false;
    }
    let mut entries = solves.get_untracked();
    let previous_best = entries
        .iter()
        .filter(|solve| solve.puzzle_key == puzzle_key)
        .filter_map(stats::normalized_time_ms)
        .min();
    let now = wall_clock_ms();
    let id = crate::models::next_solve_id(&entries, now);
    let new_solve = Solve {
        id,
        time_ms: duration_ms,
        scramble,
        puzzle_key,
        session_id,
        comment: String::new(),
        penalty,
        timestamp_ms: now,
        split_times_ms,
    };
    let is_new_personal_best = stats::normalized_time_ms(&new_solve)
        .is_some_and(|time| previous_best.is_none_or(|best| time < best));
    entries.push(new_solve);
    set_solves.set(entries.clone());
    save_snapshot(entries, set_solve_storage_error);
    is_new_personal_best
}

pub(super) fn start_timer(
    set_phase: WriteSignal<TimerPhase>,
    set_started_at: WriteSignal<f64>,
    set_elapsed: WriteSignal<f64>,
    set_pending_penalty: WriteSignal<Penalty>,
    penalty: Penalty,
    set_phase_splits: WriteSignal<Vec<u64>>,
) {
    set_started_at.set(browser_now());
    set_elapsed.set(0.0);
    set_phase_splits.set(Vec::new());
    set_pending_penalty.set(penalty);
    set_phase.set(TimerPhase::Running);
}

pub(super) fn record_phase_split(
    phase: ReadSignal<TimerPhase>,
    started_at: ReadSignal<f64>,
    splits: ReadSignal<Vec<u64>>,
    set_splits: WriteSignal<Vec<u64>>,
) -> Result<usize, &'static str> {
    if phase.get_untracked() != TimerPhase::Running {
        return Err("計測中ではありません");
    }

    let elapsed = timer::elapsed_since(started_at.get_untracked(), browser_now()) as u64;
    let mut recorded = splits.get_untracked();
    if recorded.len() >= MAX_TIMER_PHASES - 1 {
        return Err("区間は最大20個まで記録できます");
    }
    if recorded.last().is_some_and(|previous| elapsed <= *previous) || elapsed == 0 {
        return Err("前の区間より後に記録してください");
    }

    recorded.push(elapsed);
    let count = recorded.len();
    set_splits.set(recorded);
    Ok(count)
}
