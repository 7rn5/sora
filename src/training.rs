use crate::models::SavedAlgorithm;

const DAY_MS: u64 = 86_400_000;
const AGAIN_DELAY_MS: u64 = 300_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewGrade {
    Again,
    Hard,
    Good,
    Easy,
}

fn multiply_ceil(value: u32, numerator: u32, denominator: u32) -> u32 {
    value
        .saturating_mul(numerator)
        .saturating_add(denominator.saturating_sub(1))
        / denominator.max(1)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrainingProgress {
    pub experience: u64,
    pub level: u32,
    pub level_progress: u64,
    pub next_level_at: u64,
    pub completed_reviews: u64,
    pub mastered_algorithms: usize,
    pub current_streak: u32,
}

/// Points are derived from stored grade counters, so existing libraries gain progress
/// without changing the persisted Postcard schema.
pub fn progress(algorithms: &[SavedAlgorithm]) -> TrainingProgress {
    let experience = algorithms.iter().fold(0_u64, |total, algorithm| {
        let earned = u64::from(algorithm.again_count).saturating_mul(2)
            .saturating_add(u64::from(algorithm.hard_count).saturating_mul(8))
            .saturating_add(u64::from(algorithm.good_count).saturating_mul(15))
            .saturating_add(u64::from(algorithm.easy_count).saturating_mul(20));
        total.saturating_add(earned)
    });
    let level_index = experience / 100;
    let level = level_index.saturating_add(1).min(u64::from(u32::MAX)) as u32;
    TrainingProgress {
        experience,
        level,
        level_progress: experience % 100,
        next_level_at: level_index.saturating_add(1).saturating_mul(100),
        completed_reviews: algorithms.iter()
            .map(|algorithm| u64::from(algorithm.review_count))
            .sum(),
        mastered_algorithms: algorithms.iter()
            .filter(|algorithm| algorithm.repetitions >= 5)
            .count(),
        current_streak: algorithms.iter()
            .map(|algorithm| algorithm.repetitions)
            .max()
            .unwrap_or(0),
    }
}

/// Records both spaced-repetition scheduling and the elapsed time for one practice round.
pub fn apply_review_with_duration(
    algorithm: &mut SavedAlgorithm,
    grade: ReviewGrade,
    now_ms: u64,
    duration_ms: u64,
) {
    apply_review(algorithm, grade, now_ms);
    algorithm.practice_attempts = algorithm.practice_attempts.saturating_add(1);
    algorithm.practice_last_time_ms = Some(duration_ms);
    algorithm.practice_total_time_ms = algorithm.practice_total_time_ms.saturating_add(duration_ms);
    if duration_ms > 0 {
        algorithm.practice_best_time_ms = Some(
            algorithm.practice_best_time_ms
                .map_or(duration_ms, |best| best.min(duration_ms)),
        );
    }
}

pub fn apply_review(algorithm: &mut SavedAlgorithm, grade: ReviewGrade, now_ms: u64) {
    algorithm.last_practiced_at_ms = Some(now_ms);
    algorithm.review_count = algorithm.review_count.saturating_add(1);
    match grade {
        ReviewGrade::Again => algorithm.again_count = algorithm.again_count.saturating_add(1),
        ReviewGrade::Hard => algorithm.hard_count = algorithm.hard_count.saturating_add(1),
        ReviewGrade::Good => algorithm.good_count = algorithm.good_count.saturating_add(1),
        ReviewGrade::Easy => algorithm.easy_count = algorithm.easy_count.saturating_add(1),
    }

    if grade == ReviewGrade::Again {
        algorithm.repetitions = 0;
        algorithm.interval_days = 0;
        algorithm.due_at_ms = now_ms.saturating_add(AGAIN_DELAY_MS);
        return;
    }

    let next_interval = match grade {
        ReviewGrade::Again => 0,
        ReviewGrade::Hard => {
            if algorithm.repetitions == 0 {
                1
            } else {
                multiply_ceil(algorithm.interval_days.max(1), 6, 5).max(1)
            }
        }
        ReviewGrade::Good => match algorithm.repetitions {
            0 => 1,
            1 => 3,
            _ => multiply_ceil(algorithm.interval_days.max(1), 5, 2).max(1),
        },
        ReviewGrade::Easy => {
            if algorithm.repetitions == 0 {
                4
            } else {
                algorithm.interval_days.max(1).saturating_mul(3).max(1)
            }
        }
    };

    algorithm.repetitions = algorithm.repetitions.saturating_add(1);
    algorithm.interval_days = next_interval;
    algorithm.due_at_ms = now_ms.saturating_add(u64::from(next_interval).saturating_mul(DAY_MS));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn algorithm() -> SavedAlgorithm {
        SavedAlgorithm {
            id: "algorithm-1".to_string(),
            name: "Sune".to_string(),
            category: "OLL".to_string(),
            puzzle_key: "333".to_string(),
            algorithm: "R U R' U R U2 R'".to_string(),
            notes: String::new(),
            created_at_ms: 0,
            last_practiced_at_ms: None,
            due_at_ms: 0,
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
        }
    }

    #[test]
    fn practice_rounds_record_attempt_count_and_durations() {
        let mut card = algorithm();
        apply_review_with_duration(&mut card, ReviewGrade::Good, 1_000, 4_000);
        apply_review_with_duration(&mut card, ReviewGrade::Easy, 2_000, 2_500);

        assert_eq!(card.practice_attempts, 2);
        assert_eq!(card.practice_total_time_ms, 6_500);
        assert_eq!(card.practice_best_time_ms, Some(2_500));
        assert_eq!(card.practice_last_time_ms, Some(2_500));
    }

    #[test]
    fn progress_awards_xp_and_tracks_levels_and_mastery() {
        let mut card = algorithm();
        card.again_count = 1;
        card.hard_count = 2;
        card.good_count = 3;
        card.easy_count = 4;
        card.review_count = 10;
        card.repetitions = 5;

        let progress = progress(&[card]);
        assert_eq!(progress.experience, 2 + 16 + 45 + 80);
        assert_eq!(progress.level, 2);
        assert_eq!(progress.level_progress, 43);
        assert_eq!(progress.next_level_at, 200);
        assert_eq!(progress.completed_reviews, 10);
        assert_eq!(progress.mastered_algorithms, 1);
        assert_eq!(progress.current_streak, 5);
    }

    #[test]
    fn good_reviews_increase_intervals_progressively() {
        let mut card = algorithm();
        apply_review(&mut card, ReviewGrade::Good, 1_000);
        assert_eq!(card.repetitions, 1);
        assert_eq!(card.interval_days, 1);
        assert_eq!(card.due_at_ms, 1_000 + DAY_MS);

        apply_review(&mut card, ReviewGrade::Good, 2_000);
        assert_eq!(card.repetitions, 2);
        assert_eq!(card.interval_days, 3);

        apply_review(&mut card, ReviewGrade::Good, 3_000);
        assert_eq!(card.repetitions, 3);
        assert_eq!(card.interval_days, 8);
    }

    #[test]
    fn review_grades_are_accumulated_without_losing_total_history() {
        let mut card = algorithm();
        apply_review(&mut card, ReviewGrade::Again, 1_000);
        apply_review(&mut card, ReviewGrade::Hard, 2_000);
        apply_review(&mut card, ReviewGrade::Good, 3_000);
        apply_review(&mut card, ReviewGrade::Easy, 4_000);

        assert_eq!(card.review_count, 4);
        assert_eq!(card.again_count, 1);
        assert_eq!(card.hard_count, 1);
        assert_eq!(card.good_count, 1);
        assert_eq!(card.easy_count, 1);
        assert_eq!(card.repetitions, 3);
    }

    #[test]
    fn again_resets_progress_and_schedules_a_short_retry() {
        let mut card = algorithm();
        card.repetitions = 5;
        card.interval_days = 30;

        apply_review(&mut card, ReviewGrade::Again, 10_000);

        assert_eq!(card.repetitions, 0);
        assert_eq!(card.interval_days, 0);
        assert_eq!(card.last_practiced_at_ms, Some(10_000));
        assert_eq!(card.due_at_ms, 10_000 + AGAIN_DELAY_MS);
    }

    #[test]
    fn hard_and_easy_grades_use_distinct_intervals() {
        let mut hard = algorithm();
        apply_review(&mut hard, ReviewGrade::Hard, 0);
        assert_eq!(hard.interval_days, 1);
        hard.interval_days = 5;
        hard.repetitions = 2;
        apply_review(&mut hard, ReviewGrade::Hard, 1);
        assert_eq!(hard.interval_days, 6);

        let mut easy = algorithm();
        apply_review(&mut easy, ReviewGrade::Easy, 0);
        assert_eq!(easy.interval_days, 4);
        easy.repetitions = 2;
        easy.interval_days = 4;
        apply_review(&mut easy, ReviewGrade::Easy, 1);
        assert_eq!(easy.interval_days, 12);
    }
}
