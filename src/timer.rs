use crate::models::Penalty;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimerPhase {
    #[default]
    Idle,
    Armed,
    Inspection,
    Running,
    Stopped,
}

pub fn format_time_ms(milliseconds: u64) -> String {
    let centiseconds = milliseconds / 10;
    let seconds = centiseconds / 100;
    let hundredths = centiseconds % 100;
    let minutes = seconds / 60;
    let seconds_remainder = seconds % 60;

    if minutes > 0 {
        format!("{minutes}:{seconds_remainder:02}.{hundredths:02}")
    } else {
        format!("{seconds_remainder}.{hundredths:02}")
    }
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
    fn formats_seconds_and_minutes() {
        assert_eq!(format_time_ms(7_430), "7.43");
        assert_eq!(format_time_ms(59_990), "59.99");
        assert_eq!(format_time_ms(60_010), "1:00.01");
        assert_eq!(format_time_ms(125_670), "2:05.67");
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
