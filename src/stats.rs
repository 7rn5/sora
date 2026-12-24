use crate::models::{Penalty, Session, Solve};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SessionStats {
    pub solves: usize,
    pub total_time_ms: u64,
    pub dnf_rate_tenths_percent: Option<u16>,
    pub mean_tps_hundredths: Option<u64>,
    pub best_tps_hundredths: Option<u64>,
    pub worst_tps_hundredths: Option<u64>,
    pub best_single_ms: Option<u64>,
    pub worst_single_ms: Option<u64>,
    pub mean_ms: Option<u64>,
    pub stddev_ms: Option<u64>,
    pub ao5_ms: Option<u64>,
    pub ao12_ms: Option<u64>,
    pub ao50_ms: Option<u64>,
    pub ao100_ms: Option<u64>,
    pub ao1000_ms: Option<u64>,
    pub best_ao5_ms: Option<u64>,
    pub best_ao12_ms: Option<u64>,
    pub best_ao50_ms: Option<u64>,
    pub best_ao100_ms: Option<u64>,
    pub best_ao1000_ms: Option<u64>,
    pub worst_ao5_ms: Option<u64>,
    pub worst_ao12_ms: Option<u64>,
    pub worst_ao50_ms: Option<u64>,
    pub worst_ao100_ms: Option<u64>,
    pub worst_ao1000_ms: Option<u64>,
    pub mean3_ms: Option<u64>,
    pub best_mean3_ms: Option<u64>,
    pub worst_mean3_ms: Option<u64>,
    pub median_ms: Option<u64>,
    pub dnf_count: usize,
    pub plus_two_count: usize,
}

const TEN_MINUTES_MS: u64 = 600_000;

fn measured_time_ms(solve: &Solve) -> Option<u64> {
    if solve.time_ms == 0 {
        return None;
    }
    let measured = if solve.time_ms >= TEN_MINUTES_MS {
        solve.time_ms / 1_000 * 1_000
    } else {
        solve.time_ms / 10 * 10
    };

    match solve.penalty {
        Penalty::None => Some(measured),
        Penalty::PlusTwo => Some(measured.saturating_add(2_000)),
        Penalty::Dnf => None,
    }
}

/// Returns a solve time normalized to the same precision used by the statistics.
pub fn normalized_time_ms(solve: &Solve) -> Option<u64> {
    measured_time_ms(solve)
}

/// Returns the solve's turn count when its scramble is available.
pub fn scramble_move_count(solve: &Solve) -> Option<usize> {
    let scramble = solve.scramble.trim();
    if scramble.is_empty() || scramble == "手動入力" || solve.penalty == Penalty::Dnf {
        return None;
    }
    let count = scramble.split_whitespace().count();
    (count > 0).then_some(count)
}

/// Returns TPS in hundredths, using raw measured time without the +2 penalty.
pub fn turns_per_second_hundredths(solve: &Solve) -> Option<u64> {
    let moves = scramble_move_count(solve)? as u128;
    let duration_ms = if solve.time_ms >= TEN_MINUTES_MS {
        solve.time_ms / 1_000 * 1_000
    } else {
        solve.time_ms / 10 * 10
    };
    if duration_ms == 0 {
        return None;
    }
    let scaled = moves.checked_mul(100_000)?;
    Some(((scaled + u128::from(duration_ms) / 2) / u128::from(duration_ms)) as u64)
}

fn rounded_average_ms(sum_ms: u128, samples: usize) -> Option<u64> {
    if samples == 0 {
        return None;
    }

    let sample_count = samples as u128;
    let divisor =
        if sum_ms >= u128::from(TEN_MINUTES_MS) * sample_count { 1_000_u128 } else { 10_u128 };
    let rounded_units = (sum_ms + (divisor * sample_count) / 2) / (divisor * sample_count);
    Some((rounded_units * divisor) as u64)
}

pub fn trimmed_average(solves: &[Solve], count: usize) -> Option<u64> {
    if count < 3 || solves.len() < count {
        return None;
    }

    let mut values: Vec<Option<u64>> =
        solves[solves.len() - count..].iter().map(measured_time_ms).collect();

    values.sort_by_key(|value| value.unwrap_or(u64::MAX));
    values.remove(0);
    values.pop();

    if values.iter().any(Option::is_none) || values.is_empty() {
        return None;
    }

    let sum: u128 = values.iter().flatten().map(|value| u128::from(*value)).sum();
    rounded_average_ms(sum, values.len())
}

pub fn mean_of(solves: &[Solve], count: usize) -> Option<u64> {
    if count == 0 || solves.len() < count {
        return None;
    }

    let values: Vec<u64> =
        solves[solves.len() - count..].iter().map(measured_time_ms).collect::<Option<Vec<_>>>()?;
    let sum = values.iter().map(|value| u128::from(*value)).sum();
    rounded_average_ms(sum, values.len())
}

pub fn best_mean(solves: &[Solve], count: usize) -> Option<u64> {
    if count == 0 || solves.len() < count {
        return None;
    }
    solves.windows(count).filter_map(|window| mean_of(window, count)).min()
}

pub fn worst_mean(solves: &[Solve], count: usize) -> Option<u64> {
    if count == 0 || solves.len() < count {
        return None;
    }
    solves.windows(count).filter_map(|window| mean_of(window, count)).max()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NextAo5Target {
    Impossible,
    Time(u64),
}

/// Returns the slowest raw time that can still produce a new session-best AO5.
pub fn next_ao5_target(solves: &[Solve]) -> Option<NextAo5Target> {
    if solves.len() < 4 {
        return None;
    }
    let personal_best = best_average(solves, 5)?;
    let previous_four = &solves[solves.len() - 4..];

    let score_for = |time_ms: u64| -> Option<u64> {
        let mut window = previous_four.to_vec();
        let mut candidate = window.last()?.clone();
        candidate.id = u64::MAX;
        candidate.time_ms = time_ms;
        candidate.penalty = Penalty::None;
        window.push(candidate);
        trimmed_average(&window, 5)
    };

    // A zero duration is treated as missing; 10ms is the smallest measurable time.
    if score_for(10).is_none_or(|average| average >= personal_best) {
        return Some(NextAo5Target::Impossible);
    }
    let mut lowest_success = 10_u64;
    let mut highest_success = u64::MAX;
    while lowest_success < highest_success {
        let midpoint = lowest_success + (highest_success - lowest_success) / 2 + 1;
        if score_for(midpoint).is_some_and(|average| average < personal_best) {
            lowest_success = midpoint;
        } else {
            highest_success = midpoint - 1;
        }
    }

    Some(NextAo5Target::Time(lowest_success))
}

pub fn next_single_pb_target(solves: &[Solve]) -> Option<u64> {
    solves.iter().filter_map(measured_time_ms).min()?.checked_sub(1)
}

fn update_trimmed_window(
    solve: &Solve,
    values: &mut std::collections::BTreeMap<u64, usize>,
    sum_ms: &mut u128,
    dnf_count: &mut usize,
    add: bool,
) {
    if let Some(value) = measured_time_ms(solve) {
        let amount = u128::from(value);
        if add {
            *sum_ms += amount;
            *values.entry(value).or_insert(0) += 1;
        } else {
            *sum_ms = sum_ms.saturating_sub(amount);
            if let Some(count) = values.get_mut(&value) {
                if *count <= 1 {
                    values.remove(&value);
                } else {
                    *count -= 1;
                }
            }
        }
    } else if add {
        *dnf_count += 1;
    } else {
        *dnf_count = dnf_count.saturating_sub(1);
    }
}

fn trimmed_average_from_window(
    values: &std::collections::BTreeMap<u64, usize>,
    sum_ms: u128,
    count: usize,
    dnf_count: usize,
) -> Option<u64> {
    if count < 3 || dnf_count > 1 {
        return None;
    }

    let fastest = u128::from(*values.keys().next()?);
    let trimmed_sum = if dnf_count == 1 {
        sum_ms.checked_sub(fastest)?
    } else {
        let slowest = u128::from(*values.keys().next_back()?);
        sum_ms.checked_sub(fastest)?.checked_sub(slowest)?
    };
    rounded_average_ms(trimmed_sum, count - 2)
}

fn rolling_trimmed_averages(solves: &[Solve], count: usize) -> Vec<Option<u64>> {
    if count < 3 || solves.len() < count {
        return Vec::new();
    }

    let mut values = std::collections::BTreeMap::<u64, usize>::new();
    let mut sum_ms = 0_u128;
    let mut dnf_count = 0_usize;
    for solve in &solves[..count] {
        update_trimmed_window(solve, &mut values, &mut sum_ms, &mut dnf_count, true);
    }

    let windows = solves.len() - count + 1;
    let mut averages = Vec::with_capacity(windows);
    for start in 0..windows {
        averages.push(trimmed_average_from_window(&values, sum_ms, count, dnf_count));
        if start + count < solves.len() {
            update_trimmed_window(&solves[start], &mut values, &mut sum_ms, &mut dnf_count, false);
            update_trimmed_window(
                &solves[start + count],
                &mut values,
                &mut sum_ms,
                &mut dnf_count,
                true,
            );
        }
    }
    averages
}

pub fn best_average(solves: &[Solve], count: usize) -> Option<u64> {
    rolling_trimmed_averages(solves, count).into_iter().flatten().min()
}

pub fn worst_average(solves: &[Solve], count: usize) -> Option<u64> {
    rolling_trimmed_averages(solves, count).into_iter().flatten().max()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PracticeActivity {
    pub today_day: i64,
    pub today_solves: usize,
    pub today_time_ms: u64,
    pub daily_counts: Vec<(i64, usize)>,
    pub last_7_solves: usize,
    pub last_7_time_ms: u64,
    pub last_30_solves: usize,
    pub last_30_time_ms: u64,
    pub active_days_30: usize,
    pub current_streak_days: usize,
    pub longest_streak_days: usize,
}

pub fn practice_activity(
    solves: &[Solve],
    today_day: i64,
    local_day_key: impl Fn(u64) -> i64,
) -> PracticeActivity {
    const DISPLAY_DAYS: i64 = 42;

    let mut counts = std::collections::BTreeMap::<i64, usize>::new();
    let mut durations = std::collections::BTreeMap::<i64, u128>::new();
    for solve in solves {
        let day = local_day_key(solve.timestamp_ms);
        *counts.entry(day).or_insert(0) += 1;
        *durations.entry(day).or_insert(0) += u128::from(solve.time_ms);
    }

    let first_display_day = today_day.saturating_sub(DISPLAY_DAYS - 1);
    let daily_counts = (first_display_day..=today_day)
        .map(|day| (day, counts.get(&day).copied().unwrap_or(0)))
        .collect();

    let last_7_solves: usize =
        counts.range(today_day.saturating_sub(6)..=today_day).map(|(_, count)| *count).sum();
    let last_7_time_ms = durations
        .range(today_day.saturating_sub(6)..=today_day)
        .map(|(_, duration)| *duration)
        .sum::<u128>()
        .min(u128::from(u64::MAX)) as u64;
    let recent_30: Vec<(i64, usize)> = counts
        .range(today_day.saturating_sub(29)..=today_day)
        .map(|(day, count)| (*day, *count))
        .collect();
    let last_30_solves = recent_30.iter().map(|(_, count)| *count).sum();
    let last_30_time_ms = durations
        .range(today_day.saturating_sub(29)..=today_day)
        .map(|(_, duration)| *duration)
        .sum::<u128>()
        .min(u128::from(u64::MAX)) as u64;
    let active_days_30 = recent_30.len();

    let today_solves = counts.get(&today_day).copied().unwrap_or(0);
    let today_time_ms =
        durations.get(&today_day).copied().unwrap_or(0).min(u128::from(u64::MAX)) as u64;

    let mut streak_cursor =
        if counts.contains_key(&today_day) { today_day } else { today_day.saturating_sub(1) };
    let mut current_streak_days = 0;
    while counts.contains_key(&streak_cursor) {
        current_streak_days += 1;
        let Some(previous_day) = streak_cursor.checked_sub(1) else {
            break;
        };
        streak_cursor = previous_day;
    }

    let mut longest_streak_days = 0;
    let mut running_streak = 0;
    let mut previous_day: Option<i64> = None;
    for day in counts.keys().copied() {
        if previous_day.is_some_and(|previous| previous.checked_add(1) == Some(day)) {
            running_streak += 1;
        } else {
            running_streak = 1;
        }
        longest_streak_days = longest_streak_days.max(running_streak);
        previous_day = Some(day);
    }

    PracticeActivity {
        today_day,
        today_solves,
        today_time_ms,
        daily_counts,
        last_7_solves,
        last_7_time_ms,
        last_30_solves,
        last_30_time_ms,
        active_days_30,
        current_streak_days,
        longest_streak_days,
    }
}

/// Returns the latest rolling trimmed averages in chronological order.
/// A missing value represents a window whose trimmed average is DNF.
pub fn rolling_averages(solves: &[Solve], count: usize, limit: usize) -> Vec<Option<u64>> {
    if count < 3 || limit == 0 || solves.len() < count {
        return Vec::new();
    }

    let total_windows = solves.len() - count + 1;
    let desired_windows = total_windows.min(limit);
    let first_solve = solves.len() - (desired_windows + count - 1);

    rolling_trimmed_averages(&solves[first_solve..], count)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionComparison {
    pub session_id: String,
    pub session_name: String,
    pub solve_count: usize,
    pub best_single_ms: Option<u64>,
    pub mean_ms: Option<u64>,
    pub ao5_ms: Option<u64>,
    pub mean3_ms: Option<u64>,
    pub dnf_count: usize,
}

pub fn compare_sessions(
    solves: &[Solve],
    sessions: &[Session],
    puzzle_key: &str,
) -> Vec<SessionComparison> {
    sessions
        .iter()
        .map(|session| {
            let mut session_solves: Vec<Solve> = solves
                .iter()
                .filter(|solve| solve.session_id == session.id && solve.puzzle_key == puzzle_key)
                .cloned()
                .collect();
            session_solves.sort_by_key(|solve| (solve.timestamp_ms, solve.id));
            let session_stats = calculate(&session_solves);
            SessionComparison {
                session_id: session.id.clone(),
                session_name: session.name.clone(),
                solve_count: session_stats.solves,
                best_single_ms: session_stats.best_single_ms,
                mean_ms: session_stats.mean_ms,
                ao5_ms: session_stats.ao5_ms,
                mean3_ms: session_stats.mean3_ms,
                dnf_count: session_stats.dnf_count,
            }
        })
        .collect()
}

pub fn time_distribution(solves: &[Solve], bucket_size_ms: u64) -> Vec<(u64, usize)> {
    if bucket_size_ms == 0 {
        return Vec::new();
    }

    let mut buckets = std::collections::BTreeMap::<u64, usize>::new();
    for time_ms in solves.iter().filter_map(measured_time_ms) {
        let bucket_start = (time_ms / bucket_size_ms) * bucket_size_ms;
        *buckets.entry(bucket_start).or_insert(0) += 1;
    }
    buckets.into_iter().collect()
}

pub fn phase_durations_ms(solve: &Solve) -> Vec<u64> {
    if solve.time_ms == 0 || solve.split_times_ms.is_empty() {
        return Vec::new();
    }

    let mut previous = 0_u64;
    let mut durations = Vec::with_capacity(solve.split_times_ms.len() + 1);
    for &split in &solve.split_times_ms {
        if split <= previous || split >= solve.time_ms {
            return Vec::new();
        }
        durations.push(split - previous);
        previous = split;
    }
    durations.push(solve.time_ms - previous);
    durations
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PhaseStatistics {
    pub phase_number: usize,
    pub samples: usize,
    pub mean_ms: Option<u64>,
    pub best_ms: Option<u64>,
    pub worst_ms: Option<u64>,
    pub median_ms: Option<u64>,
    pub stddev_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PersonalBestPoint {
    pub attempt_number: usize,
    pub timestamp_ms: u64,
    pub time_ms: u64,
    pub improvement_ms: Option<u64>,
}

pub fn personal_best_progress(solves: &[Solve]) -> Vec<PersonalBestPoint> {
    let mut ordered = solves.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|solve| (solve.timestamp_ms, solve.id));

    let mut best_ms = None::<u64>;
    let mut points = Vec::new();
    for (index, solve) in ordered.into_iter().enumerate() {
        let Some(time_ms) = measured_time_ms(solve) else {
            continue;
        };
        if best_ms.is_none_or(|previous| time_ms < previous) {
            let improvement_ms = best_ms.map(|previous| previous.saturating_sub(time_ms));
            points.push(PersonalBestPoint {
                attempt_number: index + 1,
                timestamp_ms: solve.timestamp_ms,
                time_ms,
                improvement_ms,
            });
            best_ms = Some(time_ms);
        }
    }

    points
}

pub fn phase_statistics(solves: &[Solve]) -> Vec<PhaseStatistics> {
    let mut phases = Vec::<Vec<u64>>::new();

    for solve in solves {
        for (index, duration) in phase_durations_ms(solve).into_iter().enumerate() {
            if phases.len() <= index {
                phases.resize_with(index + 1, Vec::new);
            }
            phases[index].push(duration);
        }
    }

    phases
        .into_iter()
        .enumerate()
        .map(|(index, mut values)| {
            values.sort_unstable();
            let samples = values.len();
            let sum = values.iter().map(|value| u128::from(*value)).sum::<u128>();
            let mean_ms = (samples > 0).then(|| (sum / samples as u128) as u64);
            let median_ms = match samples {
                0 => None,
                length if length % 2 == 1 => Some(values[length / 2]),
                length => Some(
                    ((u128::from(values[length / 2 - 1]) + u128::from(values[length / 2])) / 2)
                        as u64,
                ),
            };
            let stddev_ms = mean_ms.map(|mean| {
                let variance = values
                    .iter()
                    .map(|value| {
                        let difference = *value as f64 - mean as f64;
                        difference * difference
                    })
                    .sum::<f64>()
                    / samples as f64;
                variance.sqrt().round() as u64
            });

            PhaseStatistics {
                phase_number: index + 1,
                samples,
                mean_ms,
                best_ms: values.first().copied(),
                worst_ms: values.last().copied(),
                median_ms,
                stddev_ms,
            }
        })
        .collect()
}

pub fn calculate(solves: &[Solve]) -> SessionStats {
    let valid: Vec<u64> = solves.iter().filter_map(measured_time_ms).collect();
    let total_time_sum = solves.iter().map(|solve| u128::from(solve.time_ms)).sum::<u128>();
    let total_time_ms = total_time_sum.min(u128::from(u64::MAX)) as u64;
    let dnf_count = solves.iter().filter(|solve| solve.penalty == Penalty::Dnf).count();
    let dnf_rate_tenths_percent = (!solves.is_empty()).then(|| {
        ((dnf_count as u128 * 1_000 + solves.len() as u128 / 2) / solves.len() as u128) as u16
    });
    let tps_values = solves.iter().filter_map(turns_per_second_hundredths).collect::<Vec<_>>();
    let mean_tps_hundredths = (!tps_values.is_empty()).then(|| {
        ((tps_values.iter().map(|value| u128::from(*value)).sum::<u128>()
            + tps_values.len() as u128 / 2)
            / tps_values.len() as u128) as u64
    });
    let best_tps_hundredths = tps_values.iter().copied().max();
    let worst_tps_hundredths = tps_values.iter().copied().min();
    let mean_sum: u128 = valid.iter().map(|value| u128::from(*value)).sum();
    let mean_ms = rounded_average_ms(mean_sum, valid.len());
    let stddev_ms = if valid.is_empty() {
        None
    } else {
        let mean = valid.iter().map(|value| *value as f64).sum::<f64>() / valid.len() as f64;
        let variance = valid
            .iter()
            .map(|value| {
                let difference = *value as f64 - mean;
                difference * difference
            })
            .sum::<f64>()
            / valid.len() as f64;
        Some(variance.sqrt().round() as u64)
    };
    let mut ordered = valid.clone();
    ordered.sort_unstable();
    let median_ms = match ordered.len() {
        0 => None,
        length if length % 2 == 1 => Some(ordered[length / 2]),
        length => rounded_average_ms(
            u128::from(ordered[length / 2 - 1]) + u128::from(ordered[length / 2]),
            2,
        ),
    };

    SessionStats {
        solves: solves.len(),
        total_time_ms,
        dnf_rate_tenths_percent,
        mean_tps_hundredths,
        best_tps_hundredths,
        worst_tps_hundredths,
        best_single_ms: valid.iter().copied().min(),
        worst_single_ms: valid.iter().copied().max(),
        mean_ms,
        stddev_ms,
        ao5_ms: trimmed_average(solves, 5),
        ao12_ms: trimmed_average(solves, 12),
        ao50_ms: trimmed_average(solves, 50),
        ao100_ms: trimmed_average(solves, 100),
        ao1000_ms: trimmed_average(solves, 1_000),
        best_ao5_ms: best_average(solves, 5),
        best_ao12_ms: best_average(solves, 12),
        best_ao50_ms: best_average(solves, 50),
        best_ao100_ms: best_average(solves, 100),
        best_ao1000_ms: best_average(solves, 1_000),
        worst_ao5_ms: worst_average(solves, 5),
        worst_ao12_ms: worst_average(solves, 12),
        worst_ao50_ms: worst_average(solves, 50),
        worst_ao100_ms: worst_average(solves, 100),
        worst_ao1000_ms: worst_average(solves, 1_000),
        mean3_ms: mean_of(solves, 3),
        best_mean3_ms: best_mean(solves, 3),
        worst_mean3_ms: worst_mean(solves, 3),
        median_ms,
        dnf_count,
        plus_two_count: solves.iter().filter(|solve| solve.penalty == Penalty::PlusTwo).count(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solve(id: u64, time_ms: u64, penalty: Penalty) -> Solve {
        Solve {
            id,
            time_ms,
            scramble: String::new(),
            puzzle_key: "333".to_string(),
            session_id: "default".to_string(),
            comment: String::new(),
            penalty,
            timestamp_ms: id,
            split_times_ms: Vec::new(),
        }
    }

    #[test]
    fn calculates_tps_from_scramble_moves_and_raw_time() {
        let mut first = solve(1, 10_000, Penalty::None);
        first.scramble = "R U R' U' F2".to_string();
        let mut second = solve(2, 20_000, Penalty::PlusTwo);
        second.scramble = "R U R' U'".to_string();
        let mut dnf = solve(3, 15_000, Penalty::Dnf);
        dnf.scramble = "R U R'".to_string();

        assert_eq!(scramble_move_count(&first), Some(5));
        assert_eq!(turns_per_second_hundredths(&first), Some(50));
        assert_eq!(turns_per_second_hundredths(&second), Some(20));
        assert_eq!(turns_per_second_hundredths(&dnf), None);

        let result = calculate(&[first, second, dnf]);
        assert_eq!(result.mean_tps_hundredths, Some(35));
        assert_eq!(result.best_tps_hundredths, Some(50));
        assert_eq!(result.worst_tps_hundredths, Some(20));
    }

    #[test]
    fn tps_is_unavailable_for_manual_or_zero_duration_solves() {
        let mut manual = solve(1, 10_000, Penalty::None);
        manual.scramble = "手動入力".to_string();
        assert_eq!(turns_per_second_hundredths(&manual), None);
        let mut zero = solve(2, 0, Penalty::None);
        zero.scramble = "R U".to_string();
        assert_eq!(turns_per_second_hundredths(&zero), None);
    }

    #[test]
    fn normalized_solve_time_matches_statistical_precision() {
        assert_eq!(normalized_time_ms(&solve(1, 12_349, Penalty::None)), Some(12_340));
        assert_eq!(normalized_time_ms(&solve(2, 600_999, Penalty::None)), Some(600_000));
        assert_eq!(normalized_time_ms(&solve(3, 10_000, Penalty::PlusTwo)), Some(12_000));
        assert_eq!(normalized_time_ms(&solve(4, 10_000, Penalty::Dnf)), None);
        assert_eq!(normalized_time_ms(&solve(5, 0, Penalty::None)), None);
        assert_eq!(normalized_time_ms(&solve(6, 0, Penalty::PlusTwo)), None);
    }

    #[test]
    fn total_time_uses_raw_solve_duration_and_dnf_rate_uses_all_attempts() {
        let solves = vec![
            solve(1, 10_000, Penalty::None),
            solve(2, 11_000, Penalty::PlusTwo),
            solve(3, 0, Penalty::Dnf),
        ];
        let result = calculate(&solves);
        assert_eq!(result.total_time_ms, 21_000);
        assert_eq!(result.dnf_count, 1);
        assert_eq!(result.dnf_rate_tenths_percent, Some(333));
    }

    #[test]
    fn total_time_and_dnf_rate_are_zero_for_empty_history() {
        let result = calculate(&[]);
        assert_eq!(result.total_time_ms, 0);
        assert_eq!(result.dnf_rate_tenths_percent, None);
    }

    #[test]
    fn calculates_long_rolling_averages_when_enough_solves_exist() {
        let solves = (1..=1_000)
            .map(|id| solve(id, 10_000 + (id % 10) * 100, Penalty::None))
            .collect::<Vec<_>>();
        let result = calculate(&solves);

        assert_eq!(result.ao5_ms, Some(10_700));
        assert_eq!(result.ao12_ms, Some(10_450));
        assert_eq!(result.ao50_ms, Some(10_450));
        assert_eq!(result.ao100_ms, Some(10_450));
        assert_eq!(result.ao1000_ms, Some(10_450));
        assert_eq!(result.best_ao50_ms, Some(10_450));
        assert_eq!(result.worst_ao1000_ms, Some(10_450));
    }

    #[test]
    fn long_rolling_averages_are_unavailable_below_their_window_size() {
        let solves = (1..=999)
            .map(|id| solve(id, 10_000 + (id % 10) * 100, Penalty::None))
            .collect::<Vec<_>>();
        let result = calculate(&solves);

        assert_eq!(result.ao50_ms, Some(10_450));
        assert_eq!(result.ao100_ms, Some(10_450));
        assert_eq!(result.ao1000_ms, None);
        assert_eq!(result.best_ao1000_ms, None);
        assert_eq!(result.worst_ao1000_ms, None);
    }

    #[test]
    fn mean_of_three_uses_all_attempts_and_requires_three_valid_solves() {
        let solves = vec![
            solve(1, 10_000, Penalty::None),
            solve(2, 11_000, Penalty::None),
            solve(3, 12_000, Penalty::None),
        ];
        assert_eq!(mean_of(&solves, 3), Some(11_000));
        assert_eq!(best_mean(&solves, 3), Some(11_000));
        assert_eq!(worst_mean(&solves, 3), Some(11_000));

        let mut with_dnf = solves.clone();
        with_dnf[1].penalty = Penalty::Dnf;
        assert_eq!(mean_of(&with_dnf, 3), None);
        assert_eq!(mean_of(&solves[..2], 3), None);
        assert_eq!(mean_of(&solves, 0), None);
    }

    #[test]
    fn best_and_worst_mean_of_three_scan_all_windows() {
        let solves = vec![
            solve(1, 10_000, Penalty::None),
            solve(2, 11_000, Penalty::None),
            solve(3, 12_000, Penalty::None),
            solve(4, 15_000, Penalty::None),
            solve(5, 16_000, Penalty::None),
        ];
        assert_eq!(best_mean(&solves, 3), Some(11_000));
        assert_eq!(worst_mean(&solves, 3), Some(14_330));
    }

    #[test]
    fn averages_round_to_the_nearest_hundredth_after_truncating_solves() {
        let solves = vec![
            solve(1, 9_999, Penalty::None),
            solve(2, 10_009, Penalty::None),
            solve(3, 10_019, Penalty::None),
            solve(4, 10_019, Penalty::None),
            solve(5, 10_029, Penalty::None),
        ];
        assert_eq!(trimmed_average(&solves, 5), Some(10_010));
        assert_eq!(calculate(&solves).mean_ms, Some(10_010));
    }

    #[test]
    fn ten_minute_attempts_are_truncated_to_whole_seconds() {
        let solves = vec![
            solve(1, 600_999, Penalty::None),
            solve(2, 601_999, Penalty::None),
            solve(3, 602_999, Penalty::None),
        ];
        assert_eq!(calculate(&solves).best_single_ms, Some(600_000));
        assert_eq!(calculate(&solves).mean_ms, Some(601_000));
    }

    #[test]
    fn ten_minute_averages_round_to_the_nearest_second() {
        let solves = vec![
            solve(1, 599_990, Penalty::None),
            solve(2, 600_010, Penalty::None),
            solve(3, 600_510, Penalty::None),
            solve(4, 601_010, Penalty::None),
            solve(5, 601_510, Penalty::None),
        ];
        assert_eq!(trimmed_average(&solves, 5), Some(600_000));
    }

    #[test]
    fn ao5_trims_one_fastest_and_one_slowest() {
        let solves = vec![
            solve(1, 10_000, Penalty::None),
            solve(2, 11_000, Penalty::None),
            solve(3, 12_000, Penalty::None),
            solve(4, 13_000, Penalty::None),
            solve(5, 20_000, Penalty::None),
        ];
        assert_eq!(trimmed_average(&solves, 5), Some(12_000));
    }

    #[test]
    fn one_dnf_is_trimmed_as_the_slowest_result() {
        let solves = vec![
            solve(1, 10_000, Penalty::None),
            solve(2, 11_000, Penalty::None),
            solve(3, 12_000, Penalty::None),
            solve(4, 13_000, Penalty::None),
            solve(5, 20_000, Penalty::Dnf),
        ];
        assert_eq!(trimmed_average(&solves, 5), Some(12_000));
    }

    #[test]
    fn two_dnfs_leave_a_dnf_in_the_average() {
        let solves = vec![
            solve(1, 10_000, Penalty::None),
            solve(2, 11_000, Penalty::None),
            solve(3, 12_000, Penalty::None),
            solve(4, 13_000, Penalty::Dnf),
            solve(5, 20_000, Penalty::Dnf),
        ];
        assert_eq!(trimmed_average(&solves, 5), None);
    }

    #[test]
    fn groups_effective_times_into_five_second_buckets() {
        let solves = vec![
            solve(1, 10_000, Penalty::None),
            solve(2, 12_000, Penalty::PlusTwo),
            solve(3, 14_000, Penalty::None),
            solve(4, 20_000, Penalty::Dnf),
            solve(5, 17_500, Penalty::None),
        ];
        assert_eq!(time_distribution(&solves, 5_000), vec![(10_000, 3), (15_000, 1)]);
        assert!(time_distribution(&solves, 0).is_empty());
    }

    #[test]
    fn phase_splits_are_converted_to_segment_durations() {
        let mut entry = solve(1, 12_340, Penalty::None);
        entry.split_times_ms = vec![3_000, 8_000];
        assert_eq!(phase_durations_ms(&entry), vec![3_000, 5_000, 4_340]);

        entry.split_times_ms = vec![8_000, 3_000];
        assert!(phase_durations_ms(&entry).is_empty());

        entry.split_times_ms = vec![12_340];
        assert!(phase_durations_ms(&entry).is_empty());

        let mut dnf_entry = solve(2, 12_340, Penalty::Dnf);
        dnf_entry.split_times_ms = vec![3_000, 8_000];
        assert_eq!(phase_durations_ms(&dnf_entry), vec![3_000, 5_000, 4_340]);
    }

    #[test]
    fn next_single_pb_target_is_one_millisecond_faster_than_current_best() {
        let solves = vec![
            solve(1, 12_340, Penalty::None),
            solve(2, 10_000, Penalty::PlusTwo),
            solve(3, 8_000, Penalty::Dnf),
        ];
        assert_eq!(next_single_pb_target(&solves), Some(11_999));
        assert_eq!(next_single_pb_target(&[]), None);
    }

    #[test]
    fn next_ao5_target_returns_a_boundary_for_a_new_personal_best() {
        let solves = vec![
            solve(1, 60_000, Penalty::None),
            solve(2, 70_000, Penalty::None),
            solve(3, 80_000, Penalty::None),
            solve(4, 90_000, Penalty::None),
            solve(5, 100_000, Penalty::None),
            solve(6, 10_000, Penalty::None),
            solve(7, 100_000, Penalty::None),
            solve(8, 110_000, Penalty::None),
            solve(9, 120_000, Penalty::None),
        ];
        let target = next_ao5_target(&solves);
        let Some(NextAo5Target::Time(target_ms)) = target else {
            panic!("a finite AO5 target should exist");
        };

        let mut window = solves[solves.len() - 4..].to_vec();
        let mut candidate = window.last().unwrap().clone();
        candidate.time_ms = target_ms;
        candidate.penalty = Penalty::None;
        window.push(candidate.clone());
        assert!(trimmed_average(&window, 5).unwrap() < best_average(&solves, 5).unwrap());

        candidate.time_ms = target_ms.saturating_add(1);
        let mut slower_window = solves[solves.len() - 4..].to_vec();
        slower_window.push(candidate);
        assert!(trimmed_average(&slower_window, 5).unwrap() >= best_average(&solves, 5).unwrap());
    }

    #[test]
    fn next_ao5_target_handles_impossible_results_and_insufficient_history() {
        let impossible = vec![
            solve(1, 10_000, Penalty::None),
            solve(2, 11_000, Penalty::None),
            solve(3, 12_000, Penalty::None),
            solve(4, 13_000, Penalty::None),
            solve(5, 20_000, Penalty::None),
        ];
        assert_eq!(next_ao5_target(&impossible), Some(NextAo5Target::Impossible));
        assert_eq!(next_ao5_target(&impossible[..3]), None);
    }

    #[test]
    fn personal_best_progress_tracks_only_strict_improvements_in_time_order() {
        let mut solves = vec![
            solve(1, 12_000, Penalty::None),
            solve(2, 10_000, Penalty::None),
            solve(3, 11_000, Penalty::None),
            solve(4, 8_000, Penalty::Dnf),
            solve(5, 6_000, Penalty::PlusTwo),
        ];
        for (entry, timestamp) in solves.iter_mut().zip([1_u64, 2, 3, 4, 5]) {
            entry.timestamp_ms = timestamp;
        }

        let progress = personal_best_progress(&solves);
        assert_eq!(progress.len(), 3);
        assert_eq!(progress[0].timestamp_ms, 1);
        assert_eq!(progress[0].time_ms, 12_000);
        assert_eq!(progress[0].improvement_ms, None);
        assert_eq!(progress[1].timestamp_ms, 2);
        assert_eq!(progress[1].time_ms, 10_000);
        assert_eq!(progress[1].improvement_ms, Some(2_000));
        assert_eq!(progress[2].timestamp_ms, 5);
        assert_eq!(progress[2].time_ms, 8_000);
        assert_eq!(progress[2].improvement_ms, Some(2_000));
    }

    #[test]
    fn phase_statistics_aggregates_matching_phase_positions() {
        let mut first = solve(1, 12_000, Penalty::None);
        first.split_times_ms = vec![3_000, 8_000];
        let mut second = solve(2, 15_000, Penalty::None);
        second.split_times_ms = vec![4_000, 9_000];
        let mut dnf = solve(3, 11_000, Penalty::Dnf);
        dnf.split_times_ms = vec![2_000];

        let phases = phase_statistics(&[first, second, dnf]);
        assert_eq!(phases.len(), 3);
        assert_eq!(phases[0].samples, 3);
        assert_eq!(phases[0].mean_ms, Some(3_000));
        assert_eq!(phases[0].best_ms, Some(2_000));
        assert_eq!(phases[0].worst_ms, Some(4_000));
        assert_eq!(phases[1].samples, 3);
        assert_eq!(phases[1].mean_ms, Some(6_333));
        assert_eq!(phases[2].samples, 2);
        assert_eq!(phases[2].mean_ms, Some(5_000));
    }

    #[test]
    fn practice_activity_counts_local_days_and_streaks() {
        const DAY_MS: u64 = 86_400_000;
        let mut solves = vec![
            solve(1, 10_000, Penalty::None),
            solve(2, 10_000, Penalty::None),
            solve(3, 10_000, Penalty::None),
            solve(4, 10_000, Penalty::None),
            solve(5, 10_000, Penalty::None),
            solve(6, 10_000, Penalty::None),
        ];
        for (entry, day) in solves.iter_mut().zip([95_u64, 96, 97, 99, 100, 100]) {
            entry.timestamp_ms = day * DAY_MS;
        }

        let activity = practice_activity(&solves, 100, |timestamp| (timestamp / DAY_MS) as i64);

        assert_eq!(activity.daily_counts.len(), 42);
        assert_eq!(activity.today_solves, 2);
        assert_eq!(activity.today_time_ms, 20_000);
        assert_eq!(activity.daily_counts.first(), Some(&(59, 0)));
        assert_eq!(activity.daily_counts.last(), Some(&(100, 2)));
        assert_eq!(activity.last_7_solves, 6);
        assert_eq!(activity.last_7_time_ms, 60_000);
        assert_eq!(activity.last_30_solves, 6);
        assert_eq!(activity.last_30_time_ms, 60_000);
        assert_eq!(activity.active_days_30, 5);
        assert_eq!(activity.current_streak_days, 2);
        assert_eq!(activity.longest_streak_days, 3);
    }

    #[test]
    fn practice_activity_handles_day_number_boundaries_without_overflow() {
        let minimum_day = practice_activity(&[], i64::MIN, |_| i64::MIN);
        assert_eq!(minimum_day.today_day, i64::MIN);
        assert_eq!(minimum_day.daily_counts.len(), 1);
        assert_eq!(minimum_day.current_streak_days, 0);
        assert_eq!(minimum_day.longest_streak_days, 0);

        let maximum_day = practice_activity(&[], i64::MAX, |_| i64::MAX);
        assert_eq!(maximum_day.today_day, i64::MAX);
        assert_eq!(maximum_day.daily_counts.len(), 42);
        assert_eq!(maximum_day.current_streak_days, 0);
        assert_eq!(maximum_day.longest_streak_days, 0);
    }

    #[test]
    fn practice_activity_streaks_do_not_overflow_at_day_boundaries() {
        let mut solves = vec![solve(1, 10_000, Penalty::None), solve(2, 10_000, Penalty::None)];
        solves[0].timestamp_ms = 1;
        solves[1].timestamp_ms = 2;

        let minimum_streak = practice_activity(&solves, i64::MIN, |_| i64::MIN);
        assert_eq!(minimum_streak.current_streak_days, 1);
        assert_eq!(minimum_streak.longest_streak_days, 1);

        let maximum_streak = practice_activity(&solves, i64::MAX, |timestamp| {
            if timestamp == 1 {
                i64::MAX - 1
            } else {
                i64::MAX
            }
        });
        assert_eq!(maximum_streak.current_streak_days, 2);
        assert_eq!(maximum_streak.longest_streak_days, 2);
    }

    #[test]
    fn rolling_trimmed_averages_match_individual_window_calculations() {
        let source = [
            (10_000, Penalty::None),
            (12_000, Penalty::None),
            (11_000, Penalty::None),
            (14_000, Penalty::None),
            (13_000, Penalty::None),
            (0, Penalty::Dnf),
            (15_000, Penalty::None),
            (9_000, Penalty::PlusTwo),
            (17_000, Penalty::None),
        ];
        let solves = source
            .iter()
            .enumerate()
            .map(|(index, (time, penalty))| solve(index as u64 + 1, *time, *penalty))
            .collect::<Vec<_>>();

        for count in 3..=solves.len() {
            let expected = solves
                .windows(count)
                .map(|window| trimmed_average(window, count))
                .collect::<Vec<_>>();
            assert_eq!(rolling_trimmed_averages(&solves, count), expected);
        }
    }

    #[test]
    fn rolling_trimmed_averages_trims_one_dnf_but_rejects_two() {
        let one_dnf = vec![
            solve(1, 10_000, Penalty::None),
            solve(2, 11_000, Penalty::None),
            solve(3, 0, Penalty::Dnf),
            solve(4, 13_000, Penalty::None),
            solve(5, 14_000, Penalty::None),
        ];
        assert_eq!(rolling_trimmed_averages(&one_dnf, 5), vec![trimmed_average(&one_dnf, 5)]);

        let two_dnf = vec![
            solve(1, 10_000, Penalty::None),
            solve(2, 0, Penalty::Dnf),
            solve(3, 0, Penalty::Dnf),
            solve(4, 13_000, Penalty::None),
            solve(5, 14_000, Penalty::None),
        ];
        assert_eq!(rolling_trimmed_averages(&two_dnf, 5), vec![None]);
    }

    #[test]
    fn calculates_best_and_worst_rolling_averages() {
        let solves =
            (1..=7).map(|id| solve(id, id * 1_000 + 9_000, Penalty::None)).collect::<Vec<_>>();
        let result = calculate(&solves);

        assert_eq!(result.best_ao5_ms, Some(12_000));
        assert_eq!(result.worst_ao5_ms, Some(14_000));
        assert_eq!(result.worst_ao12_ms, None);
        assert_eq!(worst_average(&solves, 2), None);
    }

    #[test]
    fn rolling_averages_returns_the_latest_windows_in_order() {
        let solves =
            (1..=7).map(|id| solve(id, id * 1_000 + 9_000, Penalty::None)).collect::<Vec<_>>();

        assert_eq!(rolling_averages(&solves, 5, 2), vec![Some(13_000), Some(14_000)]);
        assert!(rolling_averages(&solves, 12, 20).is_empty());
        assert!(rolling_averages(&solves, 5, 0).is_empty());
        assert!(rolling_averages(&solves, 2, 10).is_empty());
    }

    #[test]
    fn rolling_averages_matches_reference_for_window_sizes_and_limits() {
        let source = [
            (10_000, Penalty::None),
            (12_000, Penalty::None),
            (11_000, Penalty::None),
            (14_000, Penalty::None),
            (13_000, Penalty::None),
            (0, Penalty::Dnf),
            (15_000, Penalty::None),
            (9_000, Penalty::PlusTwo),
            (17_000, Penalty::None),
            (16_000, Penalty::None),
            (0, Penalty::Dnf),
            (18_000, Penalty::None),
        ];
        let solves = source
            .iter()
            .enumerate()
            .map(|(index, (time, penalty))| solve(index as u64 + 1, *time, *penalty))
            .collect::<Vec<_>>();

        for count in 3..=solves.len() {
            let all_windows = solves
                .windows(count)
                .map(|window| trimmed_average(window, count))
                .collect::<Vec<_>>();

            for limit in [1, 2, 5, 20, usize::MAX] {
                let expected_start = all_windows.len().saturating_sub(limit);
                assert_eq!(
                    rolling_averages(&solves, count, limit),
                    all_windows[expected_start..],
                    "count={count}, limit={limit}"
                );
            }
        }
    }

    #[test]
    fn session_comparison_is_scoped_to_the_selected_puzzle() {
        let sessions = vec![
            Session { id: "morning".to_string(), name: "朝練".to_string(), created_at_ms: 0 },
            Session { id: "evening".to_string(), name: "夜練".to_string(), created_at_ms: 0 },
        ];
        let mut solves = vec![
            solve(1, 10_000, Penalty::None),
            solve(2, 11_000, Penalty::None),
            solve(3, 12_000, Penalty::None),
            solve(4, 13_000, Penalty::None),
            solve(5, 14_000, Penalty::None),
            solve(6, 20_000, Penalty::None),
            solve(7, 21_000, Penalty::Dnf),
        ];
        for entry in &mut solves[..5] {
            entry.session_id = "morning".to_string();
        }
        for entry in &mut solves[5..] {
            entry.session_id = "evening".to_string();
        }
        solves.push(Solve {
            id: 8,
            time_ms: 5_000,
            scramble: String::new(),
            puzzle_key: "222".to_string(),
            session_id: "morning".to_string(),
            comment: String::new(),
            penalty: Penalty::None,
            timestamp_ms: 8,
            split_times_ms: Vec::new(),
        });

        let comparison = compare_sessions(&solves, &sessions, "333");
        assert_eq!(comparison.len(), 2);
        assert_eq!(comparison[0].solve_count, 5);
        assert_eq!(comparison[0].best_single_ms, Some(10_000));
        assert_eq!(comparison[0].ao5_ms, Some(12_000));
        assert_eq!(comparison[1].solve_count, 2);
        assert_eq!(comparison[1].dnf_count, 1);
        assert_eq!(comparison[1].best_single_ms, Some(20_000));
    }

    #[test]
    fn session_comparison_uses_timestamp_order_after_imports() {
        let sessions =
            vec![Session { id: "default".to_string(), name: "Main".to_string(), created_at_ms: 0 }];
        let mut solves = vec![
            solve(6, 14_000, Penalty::None),
            solve(1, 90_000, Penalty::None),
            solve(5, 13_000, Penalty::None),
            solve(2, 10_000, Penalty::None),
            solve(4, 12_000, Penalty::None),
            solve(3, 11_000, Penalty::None),
        ];
        for solve in &mut solves {
            solve.timestamp_ms = solve.id;
        }

        let comparison = compare_sessions(&solves, &sessions, "333");
        assert_eq!(comparison[0].ao5_ms, Some(12_000));
        assert_eq!(comparison[0].best_single_ms, Some(10_000));
    }

    #[test]
    fn median_uses_the_middle_of_sorted_valid_times() {
        let solves = vec![
            solve(1, 12_000, Penalty::None),
            solve(2, 10_000, Penalty::None),
            solve(3, 14_000, Penalty::None),
            solve(4, 11_000, Penalty::None),
        ];
        assert_eq!(calculate(&solves).median_ms, Some(11_500));
    }

    #[test]
    fn calculates_worst_time_standard_deviation_and_penalty_counts() {
        let solves = vec![
            solve(1, 10_000, Penalty::None),
            solve(2, 10_000, Penalty::PlusTwo),
            solve(3, 14_000, Penalty::None),
            solve(4, 20_000, Penalty::Dnf),
        ];
        let result = calculate(&solves);
        assert_eq!(result.worst_single_ms, Some(14_000));
        assert_eq!(result.stddev_ms, Some(1_633));
        assert_eq!(result.plus_two_count, 1);
        assert_eq!(result.dnf_count, 1);
    }

    #[test]
    fn plus_two_is_included_in_statistics() {
        let solves = vec![solve(1, 10_000, Penalty::None), solve(2, 11_000, Penalty::PlusTwo)];
        assert_eq!(calculate(&solves).best_single_ms, Some(10_000));
        assert_eq!(calculate(&solves).mean_ms, Some(11_500));
    }
}
