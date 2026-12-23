use crate::models::{Penalty, Solve};
use crate::scramble::{self, PuzzleChoice, PUZZLES};
use crate::stats;
use crate::storage;
use crate::timer::{self, TimerPhase};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::KeyboardEvent;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Timer,
    Statistics,
    Settings,
}

fn browser_now() -> f64 {
    web_sys::window().and_then(|window| window.performance())
        .map(|performance| performance.now()).unwrap_or(0.0)
}

fn wall_clock_ms() -> u64 {
    js_sys::Date::now().max(0.0) as u64
}

fn solve_label(solve: &Solve) -> String {
    match solve.effective_time_ms() {
        Some(milliseconds) => format!("{}{}", timer::format_time_ms(milliseconds), solve.penalty.label()),
        None => "DNF".to_string(),
    }
}

fn save_snapshot(solves: &[Solve]) {
    if let Err(error) = storage::save_solves(solves) {
        web_sys::console::error_1(&format!("sora: {error}").into());
    }
}

fn start_timer(
    set_phase: WriteSignal<TimerPhase>,
    set_started_at: WriteSignal<f64>,
    set_elapsed: WriteSignal<f64>,
    set_pending_penalty: WriteSignal<Penalty>,
    penalty: Penalty,
) {
    set_started_at.set(browser_now());
    set_elapsed.set(0.0);
    set_pending_penalty.set(penalty);
    set_phase.set(TimerPhase::Running);
}

fn append_solve(
    solves: ReadSignal<Vec<Solve>>,
    set_solves: WriteSignal<Vec<Solve>>,
    duration_ms: u64,
    scramble: String,
    penalty: Penalty,
) {
    let mut entries = solves.get_untracked();
    let now = wall_clock_ms();
    let id = now.saturating_mul(1_000).saturating_add(entries.len() as u64);
    entries.push(Solve {
        id,
        time_ms: duration_ms,
        scramble,
        penalty,
        timestamp_ms: now,
    });
    if entries.len() > 2_000 {
        let excess = entries.len() - 2_000;
        entries.drain(0..excess);
    }
    set_solves.set(entries.clone());
    save_snapshot(&entries);
}

#[component]
pub fn App() -> impl IntoView {
    let initial_solves = storage::load_solves();
    let (solves, set_solves) = signal(initial_solves);
    let (selected_puzzle, set_selected_puzzle) = signal(PUZZLES[1]);
    // Render the application before running TNoodle's first WCA scramble generation.
    // The first 3x3 solver initialization can be expensive on mobile browsers.
    let (scramble, set_scramble) = signal(
        "R U R' U' F2 D2 L U2 B' R2 F' D L2 U' B2 R' F2 U2 L' D2".to_string(),
    );
    let (phase, set_phase) = signal(TimerPhase::Idle);
    let (elapsed_ms, set_elapsed_ms) = signal(0.0_f64);
    let (started_at, set_started_at) = signal(0.0_f64);
    let (inspection_started_at, set_inspection_started_at) = signal(0.0_f64);
    let (inspection_elapsed_ms, set_inspection_elapsed_ms) = signal(0.0_f64);
    let (inspection_enabled, set_inspection_enabled) = signal(false);
    let (armed_from_inspection, set_armed_from_inspection) = signal(false);
    let (pending_penalty, set_pending_penalty) = signal(Penalty::None);
    let (active_page, set_active_page) = signal(Page::Timer);
    let (sound_enabled, set_sound_enabled) = signal(false);
    let (compact_mode, set_compact_mode) = signal(false);
    let (status_message, set_status_message) = signal("READY TO SOLVE".to_string());

    // The interval refreshes the UI only. Elapsed time is always derived from performance.now().
    let tick_phase = phase;
    let tick_elapsed = set_elapsed_ms;
    let tick_inspection_elapsed = set_inspection_elapsed_ms;
    let tick_inspection_started = inspection_started_at;
    let tick_scramble = scramble;
    let tick_solves = solves;
    let tick_set_solves = set_solves;
    let tick_set_phase = set_phase;
    let tick_set_pending = set_pending_penalty;
    let tick_started_at = started_at;
    let callback = wasm_bindgen::closure::Closure::wrap(Box::new(move || {
        let now = browser_now();
        match tick_phase.get_untracked() {
            TimerPhase::Running => {
                tick_elapsed.set((now - tick_started_at.get_untracked()).max(0.0));
            }
            TimerPhase::Inspection => {
                let spent = (now - tick_inspection_started.get_untracked()).max(0.0);
                tick_inspection_elapsed.set(spent);
                if spent >= 17_000.0 {
                    append_solve(tick_solves, tick_set_solves, 0, tick_scramble.get_untracked(), Penalty::Dnf);
                    tick_set_pending.set(Penalty::Dnf);
                    tick_set_phase.set(TimerPhase::Stopped);
                }
            }
            _ => {}
        }
    }) as Box<dyn FnMut()>);
    if let Some(window) = web_sys::window() {
        let _ = window.set_interval_with_callback_and_timeout_and_arguments_0(
            callback.as_ref().unchecked_ref(), 16,
        );
    }
    callback.forget();

    // Defer the first TNoodle generation until after Leptos has mounted and the
    // browser has had time to paint the initial interface.
    if let Some(window) = web_sys::window() {
        let initial_puzzle = selected_puzzle.get_untracked();
        let initial_scramble = set_scramble;
        let initial_status = set_status_message;
        let callback = wasm_bindgen::closure::Closure::wrap(Box::new(move || {
            match scramble::generate(initial_puzzle) {
                Ok(next) => {
                    initial_scramble.set(next);
                    initial_status.set("NEW SCRAMBLE READY".to_string());
                }
                Err(error) => {
                    web_sys::console::error_1(&error.into());
                    initial_status.set("SCRAMBLE ERROR".to_string());
                }
            }
        }) as Box<dyn FnMut()>);
        let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            callback.as_ref().unchecked_ref(), 100,
        );
        callback.forget();
    }

    let on_key_down = move |event: KeyboardEvent| {
        if event.code() != "Space" || event.repeat() { return; }
        event.prevent_default();
        match phase.get_untracked() {
            TimerPhase::Running => {
                let duration = (browser_now() - started_at.get_untracked()).max(0.0) as u64;
                append_solve(solves, set_solves, duration, scramble.get_untracked(), pending_penalty.get_untracked());
                set_elapsed_ms.set(duration as f64);
                set_phase.set(TimerPhase::Stopped);
                set_status_message.set("SOLVE RECORDED".to_string());
            }
            TimerPhase::Idle | TimerPhase::Stopped => {
                set_armed_from_inspection.set(false);
                set_phase.set(TimerPhase::Armed);
                set_status_message.set("RELEASE TO START".to_string());
            }
            TimerPhase::Inspection => {
                set_armed_from_inspection.set(true);
                set_phase.set(TimerPhase::Armed);
                set_status_message.set("RELEASE TO START".to_string());
            }
            TimerPhase::Armed => {}
        }
    };

    let on_key_up = move |event: KeyboardEvent| {
        if event.code() != "Space" || phase.get_untracked() != TimerPhase::Armed { return; }
        event.prevent_default();
        if armed_from_inspection.get_untracked() {
            let spent = (browser_now() - inspection_started_at.get_untracked()).max(0.0);
            let penalty = timer::inspection_penalty(spent);
            if penalty == Penalty::Dnf {
                append_solve(solves, set_solves, 0, scramble.get_untracked(), Penalty::Dnf);
                set_phase.set(TimerPhase::Stopped);
                set_pending_penalty.set(Penalty::Dnf);
                set_status_message.set("INSPECTION DNF".to_string());
            } else {
                start_timer(set_phase, set_started_at, set_elapsed_ms, set_pending_penalty, penalty);
                set_status_message.set(if penalty == Penalty::PlusTwo { "INSPECTION · +2" } else { "SOLVING" }.to_string());
            }
        } else if inspection_enabled.get_untracked() {
            set_inspection_started_at.set(browser_now());
            set_inspection_elapsed_ms.set(0.0);
            set_phase.set(TimerPhase::Inspection);
            set_status_message.set("INSPECTION".to_string());
        } else {
            start_timer(set_phase, set_started_at, set_elapsed_ms, set_pending_penalty, Penalty::None);
            set_status_message.set("SOLVING".to_string());
        }
    };

    let start_or_stop = move |_| {
        match phase.get_untracked() {
            TimerPhase::Running => {
                let duration = (browser_now() - started_at.get_untracked()).max(0.0) as u64;
                append_solve(solves, set_solves, duration, scramble.get_untracked(), pending_penalty.get_untracked());
                set_elapsed_ms.set(duration as f64);
                set_phase.set(TimerPhase::Stopped);
                set_status_message.set("SOLVE RECORDED".to_string());
            }
            TimerPhase::Inspection => {
                let spent = (browser_now() - inspection_started_at.get_untracked()).max(0.0);
                let penalty = timer::inspection_penalty(spent);
                if penalty == Penalty::Dnf {
                    append_solve(solves, set_solves, 0, scramble.get_untracked(), Penalty::Dnf);
                    set_phase.set(TimerPhase::Stopped);
                    set_pending_penalty.set(Penalty::Dnf);
                    set_status_message.set("INSPECTION DNF".to_string());
                } else {
                    start_timer(set_phase, set_started_at, set_elapsed_ms, set_pending_penalty, penalty);
                    set_status_message.set("SOLVING".to_string());
                }
            }
            _ => {
                if inspection_enabled.get_untracked() {
                    set_inspection_started_at.set(browser_now());
                    set_inspection_elapsed_ms.set(0.0);
                    set_phase.set(TimerPhase::Inspection);
                    set_status_message.set("INSPECTION".to_string());
                } else {
                    start_timer(set_phase, set_started_at, set_elapsed_ms, set_pending_penalty, Penalty::None);
                    set_status_message.set("SOLVING".to_string());
                }
            }
        }
    };

    let generate_next = move |_| {
        match scramble::generate(selected_puzzle.get_untracked()) {
            Ok(next) => {
                set_scramble.set(next);
                set_phase.set(TimerPhase::Idle);
                set_elapsed_ms.set(0.0);
                set_inspection_elapsed_ms.set(0.0);
                set_pending_penalty.set(Penalty::None);
                set_status_message.set("NEW SCRAMBLE READY".to_string());
            }
            Err(error) => {
                web_sys::console::error_1(&error.into());
                set_status_message.set("SCRAMBLE ERROR".to_string());
            }
        }
    };

    let apply_penalty = move |penalty: Penalty| {
        let mut entries = solves.get_untracked();
        if let Some(last) = entries.last_mut() {
            last.penalty = penalty;
            set_solves.set(entries.clone());
            save_snapshot(&entries);
        }
    };

    let select_puzzle = move |choice: PuzzleChoice| {
        set_selected_puzzle.set(choice);
        match scramble::generate(choice) {
            Ok(next) => {
                set_scramble.set(next);
                set_phase.set(TimerPhase::Idle);
                set_elapsed_ms.set(0.0);
                set_pending_penalty.set(Penalty::None);
                set_status_message.set("EVENT CHANGED".to_string());
            }
            Err(error) => {
                web_sys::console::error_1(&error.into());
                set_status_message.set("SCRAMBLE ERROR".to_string());
            }
        }
    };

    let timer_display = move || match phase.get() {
        TimerPhase::Inspection => timer::format_inspection(inspection_elapsed_ms.get()),
        TimerPhase::Armed => "0.00".to_string(),
        _ => timer::format_time_ms(elapsed_ms.get().max(0.0) as u64),
    };
    let stat = move || stats::calculate(&solves.get());
    let history_count = move || solves.get().len();
    let best_display = move || stat().best_single_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string());
    let ao5_display = move || stat().ao5_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string());
    let ao12_display = move || stat().ao12_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string());
    let mean_display = move || stat().mean_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string());

    view! {
        <main class="app-shell" class:compact=move || compact_mode.get() tabindex="0"
            on:keydown=on_key_down on:keyup=on_key_up>
            <div class="ambient ambient-one"></div>
            <div class="ambient ambient-two"></div>
            <header class="topbar">
                <a class="brand" href="/" aria-label="sora home">
                    <span class="brand-mark">"s"<span>"."</span></span><span class="brand-word">"sora"</span>
                </a>
                <div class="topbar-center"><span class="live-dot"></span><span>"LOCAL SESSION"</span><span class="topbar-divider"></span><span class="topbar-event">{move || selected_puzzle.get().label}</span></div>
                <nav class="top-nav" aria-label="Main navigation">
                    <button class:nav-active=move || active_page.get() == Page::Timer on:click=move |_| set_active_page.set(Page::Timer)>"Timer"</button>
                    <button class:nav-active=move || active_page.get() == Page::Statistics on:click=move |_| set_active_page.set(Page::Statistics)>"Statistics"</button>
                    <button class:nav-active=move || active_page.get() == Page::Settings on:click=move |_| set_active_page.set(Page::Settings)>"Settings"</button>
                </nav>
            </header>
            <section class="workspace">
                <aside class="left-rail">
                    <div class="rail-label">"WORKSPACE"</div>
                    <button class:rail-active=move || active_page.get() == Page::Timer on:click=move |_| set_active_page.set(Page::Timer)><span class="rail-icon">"◷"</span><span>"Timer"</span></button>
                    <button class:rail-active=move || active_page.get() == Page::Statistics on:click=move |_| set_active_page.set(Page::Statistics)><span class="rail-icon">"⌁"</span><span>"Statistics"</span></button>
                    <div class="rail-divider"></div>
                    <div class="rail-label">"SESSION"</div>
                    <div class="session-card"><span class="session-indicator"></span><div><strong>"Session 01"</strong><small>"Personal bests"</small></div><span class="session-menu">"···"</span></div>
                    <div class="rail-spacer"></div>
                    <div class="rail-footer"><span class="local-lock">"◇"</span><div><strong>"Stored locally"</strong><small>"Your solves stay on this device"</small></div></div>
                </aside>
                <div class="main-content">
                    <div class="mobile-page-tabs">
                        <button class:nav-active=move || active_page.get() == Page::Timer on:click=move |_| set_active_page.set(Page::Timer)>"Timer"</button>
                        <button class:nav-active=move || active_page.get() == Page::Statistics on:click=move |_| set_active_page.set(Page::Statistics)>"Stats"</button>
                        <button class:nav-active=move || active_page.get() == Page::Settings on:click=move |_| set_active_page.set(Page::Settings)>"Settings"</button>
                    </div>
                    {move || match active_page.get() {
                        Page::Timer => view! {
                            <div class="page-heading">
                                <div><div class="eyebrow">"SPEEDCUBING / TIMER"</div><h1>"Time your next solve."</h1><p>"A quiet space for consistent progress."</p></div>
                                <div class="heading-actions"><span class="session-pill"><span class="pulse-dot"></span>"SESSION ACTIVE"</span></div>
                            </div>
                            <div class="event-selector"><div class="section-kicker">"EVENT"</div><div class="event-list">
                                {PUZZLES.iter().copied().map(|choice| {
                                    let selected = selected_puzzle;
                                    let select = select_puzzle;
                                    view! { <button class:chosen=move || selected.get() == choice on:click=move |_| select(choice)>{choice.label}</button> }
                                }).collect_view()}
                            </div></div>
                            <div class="timer-grid">
                                <section class="timer-panel">
                                    <div class="panel-topline"><div class="panel-caption"><span class="caption-dot"></span>"CURRENT SCRAMBLE"</div><div class="scramble-tools"><span class="scramble-index">"NEXT UP"</span><button class="icon-button" aria-label="Generate a new scramble" title="New scramble" on:click=generate_next><span>"↻"</span></button></div></div>
                                    <div class="scramble-text">{scramble}</div>
                                    <div class="timer-stage">
                                        <div class="timer-status"><span class="status-line"></span><span>{move || if phase.get() == TimerPhase::Inspection { "INSPECTION".to_string() } else { status_message.get() }}</span>
                                            {move || if phase.get() == TimerPhase::Inspection && inspection_elapsed_ms.get() >= 15_000.0 { view! { <span class="penalty-warning">"+2 WINDOW"</span> }.into_any() } else { view! {}.into_any() }}
                                        </div>
                                        <div class="time-readout" class:time-armed=move || phase.get() == TimerPhase::Armed class:time-running=move || phase.get() == TimerPhase::Running class:time-inspection=move || phase.get() == TimerPhase::Inspection>{timer_display}</div>
                                        <div class="timer-unit">"MINUTES : SECONDS . CENTISECONDS"</div>
                                        <div class="timer-controls"><button class="start-button" on:click=start_or_stop><span class="start-icon">{move || if phase.get() == TimerPhase::Running { "■" } else { "▶" }}</span><span>{move || if phase.get() == TimerPhase::Running { "STOP TIMER" } else if phase.get() == TimerPhase::Inspection { "START SOLVE" } else { "START TIMER" }}</span></button><span class="keyboard-hint"><kbd>"SPACE"</kbd>" hold · release to start"</span></div>
                                    </div>
                                    <div class="timer-panel-footer"><div class="precision-note"><span class="precision-icon">"◎"</span>"Monotonic high-resolution timing"</div><div class="timer-shortcuts"><span>"SPACE"</span><i>"Start / stop"</i></div></div>
                                </section>
                                <aside class="side-stack">
                                    <section class="quick-stats panel">
                                        <div class="side-heading"><span>"SESSION SNAPSHOT"</span><span class="side-menu">"···"</span></div>
                                        <div class="snapshot-primary"><div class="snapshot-label">"PERSONAL BEST"</div><div class="snapshot-value">{best_display}</div><div class="snapshot-foot"><span class="trend-up">"↗"</span>"Best single"</div></div>
                                        <div class="snapshot-grid"><div><span>"SOLVES"</span><strong>{history_count}</strong></div><div><span>"AO5"</span><strong>{ao5_display}</strong></div><div><span>"AO12"</span><strong>{ao12_display}</strong></div><div><span>"MEAN"</span><strong>{mean_display}</strong></div></div>
                                        <button class="text-link" on:click=move |_| set_active_page.set(Page::Statistics)>"View full statistics" <span>"↗"</span></button>
                                    </section>
                                    <section class="penalty-panel panel"><div class="side-heading"><span>"LAST SOLVE"</span><span class="muted-count">{move || solves.get().len().to_string()}</span></div><div class="last-solve-value">{move || solves.get().last().map(solve_label).unwrap_or_else(|| "—".to_string())}</div><div class="penalty-actions"><button on:click=move |_| apply_penalty(Penalty::None)>"OK"</button><button on:click=move |_| apply_penalty(Penalty::PlusTwo)>"+2"</button><button on:click=move |_| apply_penalty(Penalty::Dnf)>"DNF"</button></div><div class="panel-note">"Adjust the most recent result."</div></section>
                                </aside>
                            </div>
                            <section class="history-panel panel">
                                <div class="history-heading"><div><div class="section-kicker">"RECENT ACTIVITY"</div><h2>"Solve history"</h2></div><div class="history-actions"><span class="history-total">{history_count}" solves"</span><button on:click=move |_| set_active_page.set(Page::Statistics)>"All results ↗"</button></div></div>
                                <div class="history-table"><div class="history-row history-head"><span>"NO."</span><span>"TIME"</span><span>"SCRAMBLE"</span><span>"STATUS"</span></div>
                                    {move || {
                                        let entries = solves.get();
                                        if entries.is_empty() {
                                            view! { <div class="empty-history"><span class="empty-icon">"◷"</span><strong>"Your first solve starts here."</strong><small>"Hold Space, then release to start the timer."</small></div> }.into_any()
                                        } else {
                                            entries.iter().rev().take(7).enumerate().map(|(index, solve)| {
                                                let time = solve_label(solve);
                                                let scramble_preview = solve.scramble.chars().take(34).collect::<String>();
                                                let penalty_label = solve.penalty.label();
                                                view! { <div class="history-row"><span class="history-number">{format!("{:02}", entries.len() - index)}</span><strong class="history-time">{time}</strong><span class="history-scramble">{scramble_preview}</span><span class="history-status" class:status-dnf=solve.penalty == Penalty::Dnf class:status-plus=solve.penalty == Penalty::PlusTwo>{if penalty_label.is_empty() { "VALID" } else { penalty_label }}</span></div> }
                                            }).collect_view().into_any()
                                        }
                                    }}
                                </div>
                            </section>
                        }.into_any(),
                        Page::Statistics => view! {
                            <div class="page-heading"><div><div class="eyebrow">"PERFORMANCE / ANALYTICS"</div><h1>"Your progress, in focus."</h1><p>"Every solve is a data point. Watch consistency take shape."</p></div><span class="session-pill"><span class="pulse-dot"></span>"SESSION 01"</span></div>
                            <div class="stats-overview">
                                <div class="stat-tile panel"><span class="tile-label">"SOLVES"</span><strong>{history_count}</strong><small>"Recorded attempts"</small></div>
                                <div class="stat-tile panel"><span class="tile-label">"BEST SINGLE"</span><strong>{best_display}</strong><small>"Fastest valid solve"</small></div>
                                <div class="stat-tile panel"><span class="tile-label">"CURRENT AO5"</span><strong>{ao5_display}</strong><small>"Trimmed average"</small></div>
                                <div class="stat-tile panel"><span class="tile-label">"CURRENT AO12"</span><strong>{ao12_display}</strong><small>"Trimmed average"</small></div>
                            </div>
                            <div class="analytics-grid">
                                <section class="panel analytics-panel"><div class="side-heading"><span>"SESSION TREND"</span><span class="muted-count">"LATEST 12"</span></div><div class="bar-chart">
                                    {move || {
                                        let mut recent: Vec<u64> = solves.get().iter().rev().take(12).filter_map(Solve::effective_time_ms).collect();
                                        recent.reverse();
                                        let maximum = recent.iter().copied().max().unwrap_or(1).max(1) as f64;
                                        recent.into_iter().enumerate().map(|(index, value)| {
                                            let height = ((value as f64 / maximum) * 82.0).max(8.0);
                                            view! { <div class="chart-column" title=format!("{} — {}", index + 1, timer::format_time_ms(value))><div class="chart-bar" style=format!("height: {height:.1}%")></div><span>{index + 1}</span></div> }
                                        }).collect_view()
                                    }}
                                </div><div class="chart-caption"><span>"FASTER"</span><span>"SOLVE ORDER →"</span><span>"SLOWER"</span></div></section>
                                <section class="panel breakdown-panel"><div class="side-heading"><span>"SESSION BREAKDOWN"</span><span class="muted-count">"ALL TIME"</span></div><div class="breakdown-row"><span>"Mean"</span><strong>{mean_display}</strong></div><div class="breakdown-row"><span>"Best ao5"</span><strong>{move || stats::calculate(&solves.get()).best_ao5_ms.map(timer::format_time_ms).unwrap_or_else(|| "—".to_string())}</strong></div><div class="breakdown-row"><span>"DNF count"</span><strong>{move || stats::calculate(&solves.get()).dnf_count}</strong></div><div class="breakdown-row"><span>"Valid solves"</span><strong>{move || solves.get().iter().filter(|solve| solve.penalty != Penalty::Dnf).count()}</strong></div><div class="breakdown-foot">"Averages trim the fastest and slowest result, following WCA-style ao calculation."</div></section>
                            </div>
                            <section class="panel full-history"><div class="history-heading"><div><div class="section-kicker">"COMPLETE SESSION"</div><h2>"All solves"</h2></div><span class="history-total">{history_count}" total"</span></div>
                                {move || {
                                    let entries = solves.get();
                                    if entries.is_empty() {
                                        view! { <div class="empty-history"><strong>"No solves recorded yet."</strong><small>"Complete a solve to begin your statistics."</small></div> }.into_any()
                                    } else {
                                        entries.iter().rev().take(50).enumerate().map(|(index, solve)| view! { <div class="full-history-row"><span class="history-number">{format!("{:02}", entries.len() - index)}</span><strong>{solve_label(solve)}</strong><span>{solve.scramble.clone()}</span><small>{solve.timestamp_ms.to_string()}</small></div> }).collect_view().into_any()
                                    }
                                }}
                            </section>
                        }.into_any(),
                        Page::Settings => view! {
                            <div class="page-heading"><div><div class="eyebrow">"PREFERENCES / CONFIGURATION"</div><h1>"Make it yours."</h1><p>"A few thoughtful controls for the way you practice."</p></div></div>
                            <div class="settings-layout">
                                <section class="panel settings-card"><div class="settings-card-heading"><div class="settings-symbol">"◷"</div><div><h2>"Timer behavior"</h2><p>"Choose how the timer starts and responds."</p></div></div>
                                    <div class="setting-row"><div><strong>"WCA inspection"</strong><small>"Enable a 15-second inspection before each solve. 15–17 seconds adds +2; 17 seconds is DNF."</small></div><button class="toggle" class:toggle-on=move || inspection_enabled.get() on:click=move |_| set_inspection_enabled.update(|enabled| *enabled = !*enabled)><span></span></button></div>
                                    <div class="setting-row"><div><strong>"Sound feedback"</strong><small>"Subtle audio cues for start and stop. (Coming soon)"</small></div><button class="toggle" class:toggle-on=move || sound_enabled.get() on:click=move |_| set_sound_enabled.update(|enabled| *enabled = !*enabled)><span></span></button></div>
                                </section>
                                <section class="panel settings-card"><div class="settings-card-heading"><div class="settings-symbol">"▤"</div><div><h2>"Interface"</h2><p>"Tune the density of your workspace."</p></div></div>
                                    <div class="setting-row"><div><strong>"Compact layout"</strong><small>"Reduce spacing in solve history and side panels."</small></div><button class="toggle" class:toggle-on=move || compact_mode.get() on:click=move |_| set_compact_mode.update(|enabled| *enabled = !*enabled)><span></span></button></div>
                                </section>
                                <section class="panel settings-card"><div class="settings-card-heading"><div class="settings-symbol">"◇"</div><div><h2>"Your data"</h2><p>"sora stores your session locally in this browser."</p></div></div>
                                    <div class="setting-row"><div><strong>"Local solve history"</strong><small>{history_count}" solves saved on this device."</small></div><span class="local-badge">"LOCAL ONLY"</span></div>
                                    <div class="setting-row"><div><strong>"Clear session history"</strong><small>"This removes all recorded solves from this browser."</small></div><button class="danger-button" on:click=move |_| { set_solves.set(Vec::new()); save_snapshot(&[]); set_status_message.set("SESSION CLEARED".to_string()); }>"Clear history"</button></div>
                                </section>
                            </div>
                        }.into_any()
                    }}
                </div>
            </section>
            <footer class="app-footer"><span><span class="footer-mark">"s."</span>" sora "</span><span>"BUILT FOR THE NEXT PERSONAL BEST"</span><span>"RUST · WEBASSEMBLY · LOCAL FIRST"</span></footer>
        </main>
    }
}
