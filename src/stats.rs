use crate::models::{Penalty, Solve};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SessionStats {
    pub solves: usize,
    pub best_single_ms: Option<u64>,
    pub worst_single_ms: Option<u64>,
    pub mean_ms: Option<u64>,
    pub stddev_ms: Option<u64>,
    pub ao5_ms: Option<u64>,
    pub ao12_ms: Option<u64>,
    pub ao100_ms: Option<u64>,
    pub best_ao5_ms: Option<u64>,
    pub best_ao12_ms: Option<u64>,
    pub median_ms: Option<u64>,
    pub dnf_count: usize,
    pub plus_two_count: usize,
}

pub fn trimmed_average(solves: &[Solve], count: usize) -> Option<u64> {
    if count < 3 || solves.len() < count {
        return None;
    }

    let mut values: Vec<Option<u64>> = solves[solves.len() - count..]
        .iter()
        .map(Solve::effective_time_ms)
        .collect();

    values.sort_by_key(|value| value.unwrap_or(u64::MAX));
    values.remove(0);
    values.pop();

    if values.iter().any(Option::is_none) || values.is_empty() {
        return None;
    }

    let sum: u128 = values.iter().flatten().map(|value| u128::from(*value)).sum();
    Some((sum / values.len() as u128) as u64)
}

pub fn best_average(solves: &[Solve], count: usize) -> Option<u64> {
    if solves.len() < count || count < 3 {
        return None;
    }

    solves.windows(count).filter_map(|window| trimmed_average(window, count)).min()
}

pub fn time_distribution(solves: &[Solve], bucket_size_ms: u64) -> Vec<(u64, usize)> {
    if bucket_size_ms == 0 {
        return Vec::new();
    }

    let mut buckets = std::collections::BTreeMap::<u64, usize>::new();
    for time_ms in solves.iter().filter_map(Solve::effective_time_ms) {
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

pub fn calculate(solves: &[Solve]) -> SessionStats {
    let valid: Vec<u64> = solves.iter().filter_map(Solve::effective_time_ms).collect();
    let mean_ms = if valid.is_empty() {
        None
    } else {
        let sum: u128 = valid.iter().map(|value| u128::from(*value)).sum();
        Some((sum / valid.len() as u128) as u64)
    };
    let stddev_ms = if valid.is_empty() {
        None
    } else {
        let mean = valid.iter().map(|value| *value as f64).sum::<f64>() / valid.len() as f64;
        let variance = valid.iter().map(|value| {
            let difference = *value as f64 - mean;
            difference * difference
        }).sum::<f64>() / valid.len() as f64;
        Some(variance.sqrt().round() as u64)
    };
    let mut ordered = valid.clone();
    ordered.sort_unstable();
    let median_ms = match ordered.len() {
        0 => None,
        length if length % 2 == 1 => Some(ordered[length / 2]),
        length => Some(((u128::from(ordered[length / 2 - 1]) + u128::from(ordered[length / 2])) / 2) as u64),
    };

    SessionStats {
        solves: solves.len(),
        best_single_ms: valid.iter().copied().min(),
        worst_single_ms: valid.iter().copied().max(),
        mean_ms,
        stddev_ms,
        ao5_ms: trimmed_average(solves, 5),
        ao12_ms: trimmed_average(solves, 12),
        ao100_ms: trimmed_average(solves, 100),
        best_ao5_ms: best_average(solves, 5),
        best_ao12_ms: best_average(solves, 12),
        median_ms,
        dnf_count: solves.iter().filter(|solve| solve.penalty == Penalty::Dnf).count(),
        plus_two_count: solves.iter().filter(|solve| solve.penalty == Penalty::PlusTwo).count(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solve(id: u64, time_ms: u64, penalty: Penalty) -> Solve {
        Solve { id, time_ms, scramble: String::new(), puzzle_key: "333".to_string(), session_id: "default".to_string(), comment: String::new(), penalty, timestamp_ms: id, split_times_ms: Vec::new() }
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
