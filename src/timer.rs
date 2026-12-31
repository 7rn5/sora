use crate::models::Penalty;

/// Minimum hold duration before a release can start inspection or a solve.
pub const HOLD_DURATION_MS: f64 = 400.0;

/// Ignore stop input briefly after a new solve starts to prevent accidental stops.
pub const STOP_GUARD_MS: f64 = 250.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimerPhase {
    #[default]
    Idle,
    Armed,
    Inspection,
    Running,
    Stopped,
}

/// Refreshes the display at 60 FPS while timing and four times per second while idle.
/// The recorded duration is always derived from performance.now(), never from this interval.
pub fn refresh_interval_ms(phase: TimerPhase) -> i32 {
    match phase {
        TimerPhase::Armed | TimerPhase::Running | TimerPhase::Inspection => 16,
        TimerPhase::Idle | TimerPhase::Stopped => 250,
    }
}

/// Returns a finite, non-negative elapsed duration from two monotonic timestamps.
pub fn elapsed_since(started_at_ms: f64, now_ms: f64) -> f64 {
    if !started_at_ms.is_finite() || !now_ms.is_finite() || now_ms <= started_at_ms {
        return 0.0;
    }

    let elapsed = now_ms - started_at_ms;
    if elapsed.is_finite() {
        elapsed
    } else {
        0.0
    }
}

/// Returns true after the required hold duration has elapsed.
pub fn hold_is_ready(armed_at_ms: f64, now_ms: f64) -> bool {
    elapsed_since(armed_at_ms, now_ms) >= HOLD_DURATION_MS
}

/// Returns whether a running timer may be stopped without triggering the start guard.
pub fn stop_is_allowed(started_at_ms: f64, now_ms: f64) -> bool {
    elapsed_since(started_at_ms, now_ms) >= STOP_GUARD_MS
}

pub fn format_time_ms(milliseconds: u64) -> String {
    let centiseconds = milliseconds / 10;
    let seconds = centiseconds / 100;
    let hundredths = centiseconds % 100;
    let minutes = seconds / 60;
    let seconds_remainder = seconds % 60;
    let hours = minutes / 60;
    let minutes_remainder = minutes % 60;

    if hours > 0 {
        format!("{hours}:{minutes_remainder:02}:{seconds_remainder:02}.{hundredths:02}")
    } else if minutes > 0 {
        format!("{minutes}:{seconds_remainder:02}.{hundredths:02}")
    } else {
        format!("{seconds_remainder}.{hundredths:02}")
    }
}

    
/// Formats a duration without discarding the millisecond digit.
pub fn format_precise_time_ms(milliseconds: u64) -> String {
    let total_seconds = milliseconds / 1_000;
    let millisecond_part = milliseconds % 1_000;
    let seconds_remainder = total_seconds % 60;
    let total_minutes = total_seconds / 60;
    let minutes_remainder = total_minutes % 60;
    let hours = total_minutes / 60;

    if hours > 0 {
        format!("{hours}:{minutes_remainder:02}:{seconds_remainder:02}.{millisecond_part:03}")
    } else if total_minutes > 0 {
        format!("{total_minutes}:{seconds_remainder:02}.{millisecond_part:03}")
    } else {
        format!("{seconds_remainder}.{millisecond_part:03}")
    }
}

/// Inspection countdown using the same three-digit precision as the main timer.
pub fn format_precise_inspection(elapsed_ms: f64) -> String {
    let elapsed = if elapsed_ms.is_finite() { elapsed_ms.max(0.0) as u64 } else { 0 };
    if elapsed <= 15_000 {
        format_precise_time_ms(15_000 - elapsed)
    } else {
        format!("+{}", format_precise_time_ms(elapsed - 15_000))
    }
}

pub fn parse_time_ms(input: &str) -> Result<u64, String> {
    let value = input.trim();
    if value.is_empty() {
        return Err("タイムを入力してください。".to_string());
    }

    let parts: Vec<&str> = value.split(':').collect();
    if !(1..=3).contains(&parts.len()) {
        return Err("タイムは秒、分:秒、時:分:秒の形式で入力してください。".to_string());
    }

    let seconds_part = parts.last().copied().unwrap_or_default();
    let mut decimal_parts = seconds_part.split('.');
    let whole_seconds = decimal_parts.next().unwrap_or_default();
    let fraction = decimal_parts.next();
    if decimal_parts.next().is_some()
        || whole_seconds.is_empty()
        || !whole_seconds.chars().all(|character| character.is_ascii_digit())
    {
        return Err("秒の形式が正しくありません。".to_string());
    }

    let seconds = whole_seconds.parse::<u64>().map_err(|_| "タイムが大きすぎます。".to_string())?;
    let milliseconds = match fraction {
        Some(value)
            if value.is_empty()
                || value.len() > 3
                || !value.chars().all(|character| character.is_ascii_digit()) =>
        {
            return Err("小数部分は1〜3桁の数字で入力してください。".to_string());
        }
        Some(value) => {
            let parsed =
                value.parse::<u64>().map_err(|_| "小数部分が正しくありません。".to_string())?;
            match value.len() {
                1 => parsed * 100,
                2 => parsed * 10,
                _ => parsed,
            }
        }
        None => 0,
    };

    let total_seconds = match parts.as_slice() {
        [_] => seconds,
        [minutes_text, _] => {
            let minutes = minutes_text
                .parse::<u64>()
                .map_err(|_| "分の形式が正しくありません。".to_string())?;
            if seconds >= 60 {
                return Err("分:秒形式の秒は60未満にしてください。".to_string());
            }
            minutes
                .checked_mul(60)
                .and_then(|value| value.checked_add(seconds))
                .ok_or_else(|| "タイムが大きすぎます。".to_string())?
        }
        [hours_text, minutes_text, _] => {
            let hours = hours_text
                .parse::<u64>()
                .map_err(|_| "時の形式が正しくありません。".to_string())?;
            let minutes = minutes_text
                .parse::<u64>()
                .map_err(|_| "分の形式が正しくありません。".to_string())?;
            if minutes >= 60 || seconds >= 60 {
                return Err("時:分:秒形式の分と秒は60未満にしてください。".to_string());
            }
            hours
                .checked_mul(3600)
                .and_then(|value| {
                    minutes.checked_mul(60).and_then(|minute| value.checked_add(minute))
                })
                .and_then(|value| value.checked_add(seconds))
                .ok_or_else(|| "タイムが大きすぎます。".to_string())?
        }
        _ => unreachable!(),
    };

    total_seconds
        .checked_mul(1_000)
        .and_then(|value| value.checked_add(milliseconds))
        .ok_or_else(|| "タイムが大きすぎます。".to_string())
}

pub fn format_inspection(elapsed_ms: f64) -> String {
    let elapsed = elapsed_ms.max(0.0) as u64;
    if elapsed <= 15_000 {
        format_time_ms(15_000 - elapsed)
    } else {
        format!("+{}", format_time_ms(elapsed - 15_000))
    }
}

pub fn inspection_penalty(elapsed_ms: f64) -> Penalty {
    if elapsed_ms >= 17_000.0 {
        Penalty::Dnf
    } else if elapsed_ms >= 15_000.0 {
        Penalty::PlusTwo
    } else {
        Penalty::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_interval_is_fast_only_while_timing() {
        assert_eq!(refresh_interval_ms(TimerPhase::Armed), 16);
        assert_eq!(refresh_interval_ms(TimerPhase::Running), 16);
        assert_eq!(refresh_interval_ms(TimerPhase::Inspection), 16);
        assert_eq!(refresh_interval_ms(TimerPhase::Idle), 250);
        assert_eq!(refresh_interval_ms(TimerPhase::Stopped), 250);
    }

    #[test]
    fn hold_and_stop_guards_use_monotonic_elapsed_time() {
        assert!(!hold_is_ready(100.0, 499.9));
        assert!(hold_is_ready(100.0, 500.0));
        assert!(!hold_is_ready(100.0, 99.0));
        assert!(!hold_is_ready(f64::NAN, 1_000.0));

        assert!(!stop_is_allowed(100.0, 349.9));
        assert!(stop_is_allowed(100.0, 350.0));
        assert!(!stop_is_allowed(100.0, 99.0));
    }

    #[test]
    fn elapsed_time_is_finite_non_negative_and_monotonic() {
        assert_eq!(elapsed_since(100.25, 850.75), 750.5);
        assert_eq!(elapsed_since(10.0, 10.0), 0.0);
        assert_eq!(elapsed_since(20.0, 10.0), 0.0);
        assert_eq!(elapsed_since(f64::NAN, 20.0), 0.0);
        assert_eq!(elapsed_since(10.0, f64::INFINITY), 0.0);
        assert_eq!(elapsed_since(10.0, f64::NEG_INFINITY), 0.0);
    }

    #[test]
    fn formats_seconds_and_minutes() {
        assert_eq!(format_time_ms(7_430), "7.43");
        assert_eq!(format_time_ms(59_990), "59.99");
        assert_eq!(format_time_ms(60_010), "1:00.01");
        assert_eq!(format_time_ms(125_670), "2:05.67");
        assert_eq!(format_time_ms(3_723_456), "1:02:03.45");
    }

    #[test]
    fn parses_manual_times_in_all_supported_formats() {
        assert_eq!(parse_time_ms("12.34"), Ok(12_340));
        assert_eq!(parse_time_ms("1:23.45"), Ok(83_450));
        assert_eq!(parse_time_ms("1:02:03.456"), Ok(3_723_456));
        assert_eq!(parse_time_ms("8.5"), Ok(8_500));
    }

    #[test]
    fn rejects_invalid_manual_time_formats() {
        assert!(parse_time_ms("").is_err());
        assert!(parse_time_ms("1:60.00").is_err());
        assert!(parse_time_ms("1:02:60.00").is_err());
        assert!(parse_time_ms("1.2345").is_err());
        assert!(parse_time_ms("abc").is_err());
    }

    #[test]
    fn inspection_penalties_follow_wca_thresholds() {
        assert_eq!(inspection_penalty(14_999.0), Penalty::None);
        assert_eq!(inspection_penalty(15_000.0), Penalty::PlusTwo);
        assert_eq!(inspection_penalty(16_999.0), Penalty::PlusTwo);
        assert_eq!(inspection_penalty(17_000.0), Penalty::Dnf);
    }

    #[test]
    fn inspection_countdown_changes_to_overage() {
        assert_eq!(format_inspection(2_500.0), "12.50");
        assert_eq!(format_inspection(15_750.0), "+0.75");
    }
}
