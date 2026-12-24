use crate::models::{BackupDocument, Penalty, SavedAlgorithm, SavedScramble, Session, Solve};
use crate::preferences::Preferences;
use crate::timer;

/// Builds a versioned JSON backup containing every event and practice session.
pub fn backup_json(
    solves: &[Solve],
    sessions: &[Session],
    active_session_id: &str,
    active_puzzle_key: &str,
    saved_scrambles: &[SavedScramble],
    saved_algorithms: &[SavedAlgorithm],
) -> Result<String, String> {
    backup_json_document(
        solves,
        sessions,
        active_session_id,
        active_puzzle_key,
        saved_scrambles,
        saved_algorithms,
        None,
        1,
    )
}

/// Builds a portable backup including numeric RGB colors and non-image settings.
pub fn backup_json_with_preferences(
    solves: &[Solve],
    sessions: &[Session],
    active_session_id: &str,
    active_puzzle_key: &str,
    saved_scrambles: &[SavedScramble],
    saved_algorithms: &[SavedAlgorithm],
    preferences: &Preferences,
) -> Result<String, String> {
    backup_json_document(
        solves,
        sessions,
        active_session_id,
        active_puzzle_key,
        saved_scrambles,
        saved_algorithms,
        Some(preferences.to_backup_preferences()),
        2,
    )
}

fn backup_json_document(
    solves: &[Solve],
    sessions: &[Session],
    active_session_id: &str,
    active_puzzle_key: &str,
    saved_scrambles: &[SavedScramble],
    saved_algorithms: &[SavedAlgorithm],
    preferences: Option<crate::models::BackupPreferences>,
    version: u8,
) -> Result<String, String> {
    let backup = BackupDocument {
        version,
        solves: solves.to_vec(),
        sessions: sessions.to_vec(),
        active_session_id: active_session_id.to_string(),
        active_puzzle_key: active_puzzle_key.to_string(),
        saved_scrambles: saved_scrambles.to_vec(),
        saved_algorithms: saved_algorithms.to_vec(),
        preferences,
    };
    serde_json::to_string_pretty(&backup).map_err(|error| error.to_string())
}

fn csv_escape(value: &str) -> String {
    let safe_value = if matches!(value.chars().next(), Some('=' | '+' | '-' | '@' | '\t' | '\r')) {
        format!("'{value}")
    } else {
        value.to_string()
    };
    format!("\"{}\"", safe_value.replace('"', "\"\""))
}

/// Builds a UTF-8 CSV export for the currently selected event and session.
pub fn csv_document(solves: &[Solve], session_name: &str) -> String {
    let mut csv = String::from(
        "\u{FEFF}No.,Session,Event,Time (ms),Formatted Time,Penalty,Scramble,Comment,Timestamp (ms),Phase Splits\r\n",
    );

    for (index, solve) in solves.iter().enumerate() {
        let phase_splits = crate::stats::phase_durations_ms(solve)
            .iter()
            .map(|duration| timer::format_time_ms(*duration))
            .collect::<Vec<_>>()
            .join(" / ");
        let fields = [
            (index + 1).to_string(),
            session_name.to_string(),
            solve.puzzle_key.clone(),
            solve.time_ms.to_string(),
            timer::format_time_ms(solve.effective_time_ms().unwrap_or(solve.time_ms)),
            match solve.penalty {
                Penalty::None => String::new(),
                Penalty::PlusTwo => "+2".to_string(),
                Penalty::Dnf => "DNF".to_string(),
            },
            solve.scramble.clone(),
            solve.comment.clone(),
            solve.timestamp_ms.to_string(),
            phase_splits,
        ];
        csv.push_str(&fields.iter().map(|field| csv_escape(field)).collect::<Vec<_>>().join(","));
        csv.push_str("\r\n");
    }

    csv
}

#[derive(Clone, Debug, PartialEq)]
pub struct CsvImportDocument {
    pub session_name: String,
    pub puzzle_key: String,
    pub solves: Vec<Solve>,
}

fn csv_unescape_formula_prefix(value: &str) -> &str {
    let Some(unescaped) = value.strip_prefix('\'') else {
        return value;
    };
    if matches!(unescaped.chars().next(), Some('=' | '+' | '-' | '@' | '\t' | '\r')) {
        unescaped
    } else {
        value
    }
}

fn parse_delimited_rows(raw: &str, delimiter: char) -> Result<Vec<Vec<String>>, String> {
    let input = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
    let mut rows = Vec::<Vec<String>>::new();
    let mut row = Vec::<String>::new();
    let mut field = String::new();
    let mut characters = input.chars().peekable();
    let mut inside_quotes = false;
    let mut quote_closed = false;

    while let Some(character) = characters.next() {
        if inside_quotes {
            if character == '"' {
                if characters.peek() == Some(&'"') {
                    characters.next();
                    field.push('"');
                } else {
                    inside_quotes = false;
                    quote_closed = true;
                }
            } else {
                field.push(character);
            }
            continue;
        }

        if quote_closed && character != delimiter && !matches!(character, '\r' | '\n') {
            return Err("CSVの引用符の後に不正な文字があります".to_string());
        }

        match character {
            '"' if field.is_empty() && !quote_closed => inside_quotes = true,
            '"' => return Err("CSVの引用符の位置が正しくありません".to_string()),
            character if character == delimiter => {
                row.push(std::mem::take(&mut field));
                quote_closed = false;
            }
            '\r' | '\n' => {
                if character == '\r' && characters.peek() == Some(&'\n') {
                    characters.next();
                }
                row.push(std::mem::take(&mut field));
                if row.iter().any(|value| !value.is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
                quote_closed = false;
            }
            _ => field.push(character),
        }
    }

    if inside_quotes {
        return Err("CSVの引用符が閉じられていません".to_string());
    }
    if !field.is_empty() || !row.is_empty() || quote_closed {
        row.push(field);
        if row.iter().any(|value| !value.is_empty()) {
            rows.push(row);
        }
    }

    Ok(rows)
}

fn parse_csv_rows(raw: &str) -> Result<Vec<Vec<String>>, String> {
    parse_delimited_rows(raw, ',')
}

/// Parses a Sora CSV export. One file must contain a single session and puzzle.
pub fn parse_csv_document(raw: &str) -> Result<CsvImportDocument, String> {
    if raw.len() > 5 * 1024 * 1024 {
        return Err("CSVファイルは5MB以下にしてください".to_string());
    }

    let mut rows = parse_csv_rows(raw)?;
    if rows.is_empty() {
        return Err("CSVにデータがありません".to_string());
    }

    let header = [
        "No.",
        "Session",
        "Event",
        "Time (ms)",
        "Formatted Time",
        "Penalty",
        "Scramble",
        "Comment",
        "Timestamp (ms)",
        "Phase Splits",
    ];
    if rows.remove(0).iter().map(String::as_str).collect::<Vec<_>>() != header {
        return Err("SoraのCSV形式ではありません。ヘッダーを確認してください".to_string());
    }
    if rows.is_empty() {
        return Err("CSVに試技記録がありません".to_string());
    }
    let mut session_name = None::<String>;
    let mut puzzle_key = None::<String>;
    let mut solves = Vec::with_capacity(rows.len());

    for (row_index, fields) in rows.into_iter().enumerate() {
        let line_number = row_index + 2;
        if fields.len() != 10 {
            return Err(format!("{}行目の列数が正しくありません", line_number));
        }

        let _number = fields[0]
            .parse::<usize>()
            .map_err(|_| format!("{}行目の試技番号が正しくありません", line_number))?;
        let current_session = csv_unescape_formula_prefix(fields[1].trim()).trim();
        if current_session.is_empty() {
            return Err(format!("{}行目のセッション名が空です", line_number));
        }
        let current_puzzle = fields[2].trim();
        if !crate::scramble::PUZZLES.iter().any(|puzzle| puzzle.key == current_puzzle) {
            return Err(format!(
                "{}行目の種目「{}」には対応していません",
                line_number, current_puzzle
            ));
        }
        let time_ms = fields[3]
            .parse::<u64>()
            .map_err(|_| format!("{}行目のタイムが正しくありません", line_number))?;
        let penalty = match csv_unescape_formula_prefix(fields[5].trim()) {
            "" | "OK" => Penalty::None,
            "+2" => Penalty::PlusTwo,
            "DNF" => Penalty::Dnf,
            _ => return Err(format!("{}行目のペナルティが正しくありません", line_number)),
        };
        if time_ms == 0 && penalty != Penalty::Dnf {
            return Err(format!("{}行目のタイムが0です", line_number));
        }
        let timestamp_ms = fields[8]
            .parse::<u64>()
            .map_err(|_| format!("{}行目の日時が正しくありません", line_number))?;
        if timestamp_ms == 0 {
            return Err(format!("{}行目の日時が0です", line_number));
        }

        let mut split_times_ms = Vec::new();
        if !fields[9].trim().is_empty() {
            let mut cumulative = 0_u64;
            let mut segments = fields[9].split(" / ").peekable();
            while let Some(segment) = segments.next() {
                let duration = timer::parse_time_ms(segment.trim())
                    .map_err(|_| format!("{}行目の区間タイムが正しくありません", line_number))?;
                if duration == 0 {
                    return Err(format!("{}行目に0秒の区間があります", line_number));
                }
                cumulative = cumulative
                    .checked_add(duration)
                    .ok_or_else(|| format!("{}行目の区間タイムが大きすぎます", line_number))?;

                let is_last_segment = segments.peek().is_none();
                if cumulative > time_ms || (!is_last_segment && cumulative >= time_ms) {
                    return Err(format!("{}行目の区間合計が試技タイム以上です", line_number));
                }
                if !is_last_segment {
                    split_times_ms.push(cumulative);
                }
            }
            if cumulative != time_ms {
                return Err(format!("{}行目の区間合計が試技タイムと一致しません", line_number));
            }
        }

        let current_session = current_session.to_string();
        let current_puzzle = current_puzzle.to_string();
        if session_name.as_ref().is_some_and(|name| name != &current_session) {
            return Err(
                "複数セッションが含まれています。セッションごとにCSVを分けてください".to_string()
            );
        }
        if puzzle_key.as_ref().is_some_and(|key| key != &current_puzzle) {
            return Err("複数の種目が含まれています。種目ごとにCSVを分けてください".to_string());
        }
        session_name.get_or_insert(current_session);
        puzzle_key.get_or_insert(current_puzzle.clone());

        solves.push(Solve {
            id: 0,
            time_ms,
            scramble: csv_unescape_formula_prefix(&fields[6]).to_string(),
            puzzle_key: current_puzzle,
            session_id: String::new(),
            comment: csv_unescape_formula_prefix(&fields[7]).to_string(),
            penalty,
            timestamp_ms,
            split_times_ms,
        });
    }

    Ok(CsvImportDocument {
        session_name: session_name.unwrap_or_default(),
        puzzle_key: puzzle_key.unwrap_or_default(),
        solves,
    })
}

const ALGORITHM_CSV_LEGACY_HEADER: [&str; 15] = [
    "Name",
    "Category",
    "Puzzle",
    "Algorithm",
    "Notes",
    "Created At (ms)",
    "Last Practiced At (ms)",
    "Due At (ms)",
    "Repetitions",
    "Interval Days",
    "Review Count",
    "Again Count",
    "Hard Count",
    "Good Count",
    "Easy Count",
];

const ALGORITHM_CSV_HEADER: [&str; 19] = [
    "Name",
    "Category",
    "Puzzle",
    "Algorithm",
    "Notes",
    "Created At (ms)",
    "Last Practiced At (ms)",
    "Due At (ms)",
    "Repetitions",
    "Interval Days",
    "Review Count",
    "Again Count",
    "Hard Count",
    "Good Count",
    "Easy Count",
    "Practice Attempts",
    "Practice Total Time (ms)",
    "Practice Best Time (ms)",
    "Practice Last Time (ms)",
];

pub fn algorithm_csv_document(algorithms: &[SavedAlgorithm]) -> String {
    let mut csv = String::from("\u{FEFF}");
    csv.push_str(&ALGORITHM_CSV_HEADER.join(","));
    csv.push_str("\r\n");

    for algorithm in algorithms {
        let fields = [
            algorithm.name.clone(),
            algorithm.category.clone(),
            algorithm.puzzle_key.clone(),
            algorithm.algorithm.clone(),
            algorithm.notes.clone(),
            algorithm.created_at_ms.to_string(),
            algorithm.last_practiced_at_ms.map(|value| value.to_string()).unwrap_or_default(),
            algorithm.due_at_ms.to_string(),
            algorithm.repetitions.to_string(),
            algorithm.interval_days.to_string(),
            algorithm.review_count.to_string(),
            algorithm.again_count.to_string(),
            algorithm.hard_count.to_string(),
            algorithm.good_count.to_string(),
            algorithm.easy_count.to_string(),
            algorithm.practice_attempts.to_string(),
            algorithm.practice_total_time_ms.to_string(),
            algorithm.practice_best_time_ms.map(|value| value.to_string()).unwrap_or_default(),
            algorithm.practice_last_time_ms.map(|value| value.to_string()).unwrap_or_default(),
        ];
        csv.push_str(&fields.iter().map(|field| csv_escape(field)).collect::<Vec<_>>().join(","));
        csv.push_str("\r\n");
    }
    csv
}

/// Parses a Sora algorithm library CSV. IDs are regenerated to avoid collisions.
pub fn parse_algorithm_csv_document(
    raw: &str,
    imported_at_ms: u64,
) -> Result<Vec<SavedAlgorithm>, String> {
    if raw.len() > 5 * 1024 * 1024 {
        return Err("アルゴリズムCSVは5MB以下にしてください".to_string());
    }

    let mut rows = parse_delimited_rows(raw, ',')?;
    if rows.is_empty() {
        return Err("アルゴリズムCSVにデータがありません".to_string());
    }
    let header = rows.remove(0);
    let header_fields = header.iter().map(String::as_str).collect::<Vec<_>>();
    let includes_practice_times = if header_fields == ALGORITHM_CSV_HEADER {
        true
    } else if header_fields == ALGORITHM_CSV_LEGACY_HEADER {
        false
    } else {
        return Err(
            "SoraのアルゴリズムCSV形式ではありません。ヘッダーを確認してください".to_string()
        );
    };
    if rows.is_empty() {
        return Err("アルゴリズムCSVにケースがありません".to_string());
    }
    if rows.len() > 500 {
        return Err("一度に読み込めるアルゴリズムは500件までです".to_string());
    }

    let mut algorithms = Vec::with_capacity(rows.len());
    let mut seen = std::collections::HashSet::<(String, String, String, String)>::new();

    for (index, fields) in rows.into_iter().enumerate() {
        let row_number = index + 2;
        let expected_field_count = if includes_practice_times {
            ALGORITHM_CSV_HEADER.len()
        } else {
            ALGORITHM_CSV_LEGACY_HEADER.len()
        };
        if fields.len() != expected_field_count {
            return Err(format!("{}行目の列数が正しくありません", row_number));
        }
        let name = csv_unescape_formula_prefix(&fields[0]).trim().to_string();
        let category = csv_unescape_formula_prefix(&fields[1]).trim().to_string();
        let puzzle_key = fields[2].trim().to_string();
        let algorithm = csv_unescape_formula_prefix(&fields[3]).trim().to_string();
        let notes = csv_unescape_formula_prefix(&fields[4]).to_string();

        if name.is_empty() || name.chars().count() > 48 {
            return Err(format!("{}行目のケース名が正しくありません", row_number));
        }
        if !matches!(category.as_str(), "OLL" | "PLL" | "F2L" | "ZBLL" | "CLL" | "Other") {
            return Err(format!("{}行目のカテゴリが正しくありません", row_number));
        }
        if notes.chars().count() > 500 || algorithm.is_empty() || algorithm.chars().count() > 256 {
            return Err(format!("{}行目のメモまたは手順が長すぎます", row_number));
        }
        let Some(puzzle) =
            crate::scramble::PUZZLES.iter().find(|puzzle| puzzle.key == puzzle_key).copied()
        else {
            return Err(format!("{}行目の種目「{}」には対応していません", row_number, puzzle_key));
        };
        crate::scramble::validate_scramble(puzzle, &algorithm)
            .map_err(|error| format!("{}行目の手順が正しくありません: {}", row_number, error))?;

        let created_at_ms = fields[5]
            .trim()
            .parse::<u64>()
            .map_err(|_| format!("{}行目の作成日時が正しくありません", row_number))?;
        let last_practiced_at_ms = if fields[6].trim().is_empty() {
            None
        } else {
            Some(
                fields[6]
                    .trim()
                    .parse::<u64>()
                    .map_err(|_| format!("{}行目の最終練習日時が正しくありません", row_number))?,
            )
        };
        let due_at_ms = fields[7]
            .trim()
            .parse::<u64>()
            .map_err(|_| format!("{}行目の復習予定日時が正しくありません", row_number))?;
        let parse_counter = |field: &str, label: &str| {
            field
                .trim()
                .parse::<u32>()
                .map_err(|_| format!("{}行目の{}が正しくありません", row_number, label))
        };
        let repetitions = parse_counter(&fields[8], "連続成功数")?;
        let interval_days = parse_counter(&fields[9], "復習間隔")?;
        let review_count = parse_counter(&fields[10], "レビュー数")?;
        let again_count = parse_counter(&fields[11], "Again数")?;
        let hard_count = parse_counter(&fields[12], "Hard数")?;
        let good_count = parse_counter(&fields[13], "Good数")?;
        let easy_count = parse_counter(&fields[14], "Easy数")?;
        let practice_attempts = if includes_practice_times {
            parse_counter(&fields[15], "計測試行数")?
        } else {
            0
        };
        let practice_total_time_ms = if includes_practice_times {
            fields[16]
                .trim()
                .parse::<u64>()
                .map_err(|_| format!("{}行目の合計計測時間が正しくありません", row_number))?
        } else {
            0
        };
        let parse_optional_time = |field: &str, label: &str| -> Result<Option<u64>, String> {
            if field.trim().is_empty() {
                Ok(None)
            } else {
                field
                    .trim()
                    .parse::<u64>()
                    .map(Some)
                    .map_err(|_| format!("{}行目の{}が正しくありません", row_number, label))
            }
        };
        let practice_best_time_ms = if includes_practice_times {
            parse_optional_time(&fields[17], "ベスト計測時間")?
        } else {
            None
        };
        let practice_last_time_ms = if includes_practice_times {
            parse_optional_time(&fields[18], "直近計測時間")?
        } else {
            None
        };
        if practice_attempts == 0
            && (practice_best_time_ms.is_some() || practice_last_time_ms.is_some())
            || practice_attempts > 0
                && (practice_best_time_ms.is_none() || practice_last_time_ms.is_none())
        {
            return Err(format!("{}行目の計測履歴が正しくありません", row_number));
        }
        if practice_best_time_ms.is_some_and(|best| best == 0)
            || practice_last_time_ms.is_some_and(|last| last == 0)
        {
            return Err(format!("{}行目の計測時間は0より大きい必要があります", row_number));
        }
        let grade_total = u64::from(again_count)
            + u64::from(hard_count)
            + u64::from(good_count)
            + u64::from(easy_count);
        if review_count != u32::MAX && grade_total > u64::from(review_count) {
            return Err(format!("{}行目の評価履歴がレビュー数を超えています", row_number));
        }
        if repetitions > review_count {
            return Err(format!("{}行目の連続成功数がレビュー数を超えています", row_number));
        }

        let duplicate_key =
            (name.to_lowercase(), category.clone(), puzzle_key.clone(), algorithm.clone());
        if !seen.insert(duplicate_key) {
            continue;
        }
        algorithms.push(SavedAlgorithm {
            id: format!("algorithm-import-{}-{}", imported_at_ms, index),
            name,
            category,
            puzzle_key,
            algorithm,
            notes,
            created_at_ms,
            last_practiced_at_ms,
            due_at_ms,
            repetitions,
            interval_days,
            review_count,
            again_count,
            hard_count,
            good_count,
            easy_count,
            practice_attempts,
            practice_total_time_ms,
            practice_best_time_ms,
            practice_last_time_ms,
        });
    }

    if algorithms.is_empty() {
        return Err("新しく読み込めるアルゴリズムはありません".to_string());
    }
    Ok(algorithms)
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimerHistoryImportDocument {
    pub sessions: Vec<Session>,
    pub solves: Vec<Solve>,
    pub missing_timestamps: usize,
}

fn map_cstimer_puzzle(scramble_type: &str) -> Option<&'static str> {
    match scramble_type.to_ascii_lowercase().as_str() {
        "222" | "222so" => Some("222"),
        "333" | "333wca" => Some("333"),
        "333oh" => Some("333oh"),
        "333ni" => Some("333ni"),
        "333fm" => Some("333fm"),
        "444" | "444wca" => Some("444"),
        "555" | "555wca" => Some("555"),
        "666" | "666wca" => Some("666"),
        "777" | "777wca" => Some("777"),
        "444bld" | "444ni" => Some("444ni"),
        "555bld" | "555ni" => Some("555ni"),
        "pyrso" | "pyram" => Some("pyram"),
        "skbso" | "skewb" => Some("skewb"),
        "mgmp" | "minx" => Some("minx"),
        "clkwca" | "clock" => Some("clock"),
        "sqrs" | "sq1" => Some("sq1"),
        "fto" => Some("fto"),
        _ => None,
    }
}

fn cstimer_session_name(value: Option<&serde_json::Value>, key: u64) -> String {
    let name = match value {
        Some(serde_json::Value::String(name)) => name.clone(),
        Some(serde_json::Value::Number(number)) => number.to_string(),
        _ => format!("csTimer {}", key),
    };
    let name = name.trim();
    if name.is_empty() {
        format!("csTimer {}", key)
    } else {
        name.chars().take(32).collect()
    }
}

/// Parses the full JSON backup exported by csTimer.
/// Unsupported scramble types are rejected rather than being assigned to the wrong event.
pub fn parse_cstimer_json(
    raw: &str,
    imported_at_ms: u64,
) -> Result<TimerHistoryImportDocument, String> {
    if raw.len() > 10 * 1024 * 1024 {
        return Err("csTimerのJSONファイルは10MB以下にしてください".to_string());
    }

    let root: serde_json::Value = serde_json::from_str(raw)
        .map_err(|error| format!("csTimerのJSONを解析できません: {error}"))?;
    let root_object = root
        .as_object()
        .ok_or_else(|| "csTimerのJSONルートがオブジェクトではありません".to_string())?;

    let properties = root_object.get("properties").and_then(serde_json::Value::as_object);
    let metadata_value = properties.and_then(|properties| properties.get("sessionData"));
    let metadata_value = match metadata_value {
        Some(serde_json::Value::String(serialized)) => {
            serde_json::from_str::<serde_json::Value>(serialized)
                .map_err(|error| format!("csTimerのセッション情報を解析できません: {error}"))?
        }
        Some(serde_json::Value::Object(_)) => {
            metadata_value.cloned().unwrap_or(serde_json::Value::Null)
        }
        Some(serde_json::Value::Null) | None => serde_json::Value::Object(serde_json::Map::new()),
        _ => return Err("csTimerのセッション情報の形式が正しくありません".to_string()),
    };
    let metadata = metadata_value
        .as_object()
        .ok_or_else(|| "csTimerのセッション情報がオブジェクトではありません".to_string())?;

    let mut session_keys = root_object
        .keys()
        .filter_map(|name| {
            name.strip_prefix("session").and_then(|suffix| suffix.parse::<u64>().ok())
        })
        .collect::<Vec<_>>();
    if session_keys.is_empty() {
        return Err("csTimerのセッションデータが見つかりません".to_string());
    }
    session_keys.sort_unstable();
    session_keys.dedup();

    let mut ordered_keys = session_keys
        .iter()
        .map(|key| {
            let rank = metadata
                .get(&key.to_string())
                .and_then(|entry| entry.get("rank"))
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(*key);
            (rank, *key)
        })
        .collect::<Vec<_>>();
    ordered_keys.sort_unstable();

    if ordered_keys.len() > 50 {
        return Err("Soraではセッションを最大50個まで取り込めます".to_string());
    }

    // Count all attempts before allocating converted Solve records.
    let total_solve_count = ordered_keys.iter().try_fold(0_usize, |total, (_, session_key)| {
        let session_data_key = format!("session{}", session_key);
        let session_solves = root_object
            .get(&session_data_key)
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| format!("csTimerの{}の記録形式が正しくありません", session_data_key))?;
        total
            .checked_add(session_solves.len())
            .ok_or_else(|| "csTimerの試技数が大きすぎます".to_string())
    })?;
    let mut sessions = Vec::with_capacity(ordered_keys.len());
    let mut solves = Vec::with_capacity(total_solve_count);
    let mut missing_timestamps = 0_usize;

    for (_, session_key) in ordered_keys {
        let key_string = session_key.to_string();
        let session_meta = metadata.get(&key_string);
        let options = session_meta.and_then(|meta| meta.get("opt"));
        let scramble_type = options
            .and_then(|options| options.get("scrType"))
            .and_then(serde_json::Value::as_str)
            .or_else(|| {
                session_meta.and_then(|meta| meta.get("scr")).and_then(serde_json::Value::as_str)
            })
            .unwrap_or("333");

        let puzzle_key = map_cstimer_puzzle(scramble_type)
            .ok_or_else(|| format!(
                "セッション「{}」のスクランブル種別「{}」には対応していません。未対応種目を混在させずにエクスポートしてください",
                cstimer_session_name(session_meta.and_then(|meta| meta.get("name")), session_key),
                scramble_type
            ))?;
        if !crate::scramble::PUZZLES.iter().any(|puzzle| puzzle.key == puzzle_key) {
            return Err(format!("種目「{}」は現在利用できません", puzzle_key));
        }

        let session_id = format!("cstimer-{}", session_key);
        let session_data_key = format!("session{}", session_key);
        let session_solves = root_object
            .get(&session_data_key)
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| format!("csTimerの{}の記録形式が正しくありません", session_data_key))?;

        let mut earliest_timestamp = None::<u64>;
        for (solve_index, raw_solve) in session_solves.iter().enumerate() {
            let line_label = format!("{}の{}件目", session_data_key, solve_index + 1);
            let raw_parts = raw_solve
                .as_array()
                .ok_or_else(|| format!("{}の形式が正しくありません", line_label))?;
            if raw_parts.len() < 4 {
                return Err(format!("{}の要素数が不足しています", line_label));
            }

            let raw_time = raw_parts[0]
                .as_array()
                .ok_or_else(|| format!("{}のタイム情報が正しくありません", line_label))?;
            if raw_time.len() < 2 {
                return Err(format!("{}のタイム情報が不足しています", line_label));
            }
            let flag = raw_time[0]
                .as_i64()
                .ok_or_else(|| format!("{}のペナルティ情報が整数ではありません", line_label))?;
            let time_ms = raw_time[1]
                .as_u64()
                .ok_or_else(|| format!("{}のタイムが正しくありません", line_label))?;
            let penalty = match flag {
                0 => Penalty::None,
                2_000 => Penalty::PlusTwo,
                -1 => Penalty::Dnf,
                _ => return Err(format!("{}に未対応のペナルティ値{}があります", line_label, flag)),
            };
            if time_ms == 0 && penalty != Penalty::Dnf {
                return Err(format!("{}のタイムが0です", line_label));
            }

            let scramble_text = raw_parts[1]
                .as_str()
                .ok_or_else(|| format!("{}のスクランブルが文字列ではありません", line_label))?;
            let comment = raw_parts[2]
                .as_str()
                .ok_or_else(|| format!("{}のコメントが文字列ではありません", line_label))?;
            let timestamp_seconds = raw_parts[3].as_u64();
            let timestamp_ms = match timestamp_seconds {
                Some(seconds) if seconds > 0 => seconds
                    .checked_mul(1_000)
                    .ok_or_else(|| format!("{}の日時が大きすぎます", line_label))?,
                _ => {
                    missing_timestamps += 1;
                    imported_at_ms
                }
            };
            earliest_timestamp =
                Some(earliest_timestamp.map_or(timestamp_ms, |current| current.min(timestamp_ms)));

            solves.push(Solve {
                id: 0,
                time_ms,
                scramble: scramble_text.to_string(),
                puzzle_key: puzzle_key.to_string(),
                session_id: session_id.clone(),
                comment: comment.to_string(),
                penalty,
                timestamp_ms,
                split_times_ms: Vec::new(),
            });
        }

        sessions.push(Session {
            id: session_id,
            name: cstimer_session_name(session_meta.and_then(|meta| meta.get("name")), session_key),
            created_at_ms: earliest_timestamp.unwrap_or(imported_at_ms),
        });
    }

    if solves.is_empty() {
        return Err("csTimerのファイルに試技記録がありません".to_string());
    }
    Ok(TimerHistoryImportDocument { sessions, solves, missing_timestamps })
}

/// Parses the semicolon-delimited CSV format commonly exported by Twisty Timer.
pub fn parse_twisty_timer_csv(
    raw: &str,
    imported_at_ms: u64,
) -> Result<TimerHistoryImportDocument, String> {
    if raw.len() > 5 * 1024 * 1024 {
        return Err("Twisty TimerのCSVファイルは5MB以下にしてください".to_string());
    }

    let input = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
    let (header, body) = input
        .split_once('\n')
        .ok_or_else(|| "Twisty TimerのCSVにヘッダーまたは記録がありません".to_string())?;
    let header = header.trim_end_matches('\r').trim();
    let expected_comma = "Puzzle,Category,Time(millis),Date(millis),Scramble,Penalty,Comment";
    let expected_semicolon = "Puzzle;Category;Time(millis);Date(millis);Scramble;Penalty;Comment";
    if header != expected_comma && header != expected_semicolon {
        return Err("Twisty TimerのCSVヘッダーではありません".to_string());
    }

    let delimiter = if header == expected_semicolon
        || body.lines().find(|line| !line.trim().is_empty()).is_some_and(|line| line.contains(';'))
    {
        ';'
    } else {
        ','
    };
    let rows = parse_delimited_rows(body, delimiter)?;
    if rows.is_empty() {
        return Err("Twisty TimerのCSVに試技記録がありません".to_string());
    }
    let mut sessions = Vec::<Session>::new();
    let mut session_indices = std::collections::HashMap::<(String, String), usize>::new();
    let mut solves = Vec::with_capacity(rows.len());
    let mut missing_timestamps = 0_usize;

    for (row_index, fields) in rows.into_iter().enumerate() {
        let row_number = row_index + 2;
        if fields.len() != 7 {
            return Err(format!("{}行目の列数が正しくありません", row_number));
        }

        let puzzle_key = fields[0].trim();
        if !crate::scramble::PUZZLES.iter().any(|puzzle| puzzle.key == puzzle_key) {
            return Err(format!("{}行目の種目「{}」には対応していません", row_number, puzzle_key));
        }
        let category = fields[1].trim();
        let category = if category.is_empty() { "Default" } else { category };
        let time_ms = fields[2]
            .trim()
            .parse::<u64>()
            .map_err(|_| format!("{}行目のタイムが正しくありません", row_number))?;
        let penalty = match fields[5].trim() {
            "" | "0" | "OK" => Penalty::None,
            "2000" | "+2" => Penalty::PlusTwo,
            "-1" | "DNF" => Penalty::Dnf,
            other => {
                return Err(format!(
                    "{}行目に未対応のペナルティ「{}」があります",
                    row_number, other
                ))
            }
        };
        if time_ms == 0 && penalty != Penalty::Dnf {
            return Err(format!("{}行目のタイムが0です", row_number));
        }
        let raw_timestamp = fields[3]
            .trim()
            .parse::<u64>()
            .map_err(|_| format!("{}行目の日時が正しくありません", row_number))?;
        let timestamp_ms = if raw_timestamp == 0 {
            missing_timestamps += 1;
            imported_at_ms
        } else {
            raw_timestamp
        };

        let group_key = (puzzle_key.to_string(), category.to_string());
        let session_index = if let Some(index) = session_indices.get(&group_key) {
            *index
        } else {
            if sessions.len() >= 50 {
                return Err("Soraではセッションを最大50個まで取り込めます".to_string());
            }
            let index = sessions.len();
            let session_name =
                format!("{} ({})", category, puzzle_key).chars().take(32).collect::<String>();
            sessions.push(Session {
                id: format!("twisty-{}", index + 1),
                name: session_name,
                created_at_ms: timestamp_ms,
            });
            session_indices.insert(group_key.clone(), index);
            index
        };

        sessions[session_index].created_at_ms =
            sessions[session_index].created_at_ms.min(timestamp_ms);
        solves.push(Solve {
            id: 0,
            time_ms,
            scramble: fields[4].clone(),
            puzzle_key: puzzle_key.to_string(),
            session_id: sessions[session_index].id.clone(),
            comment: fields[6].clone(),
            penalty,
            timestamp_ms,
            split_times_ms: Vec::new(),
        });
    }

    Ok(TimerHistoryImportDocument { sessions, solves, missing_timestamps })
}

#[cfg(target_arch = "wasm32")]
pub fn download_text(filename: &str, mime_type: &str, contents: &str) -> Result<(), String> {
    use js_sys::Array;
    use wasm_bindgen::{JsCast, JsValue};
    use web_sys::{Blob, BlobPropertyBag, HtmlAnchorElement, Url};

    let window = web_sys::window().ok_or_else(|| "ブラウザーを利用できません".to_string())?;
    let document = window.document().ok_or_else(|| "ドキュメントを利用できません".to_string())?;
    let body = document.body().ok_or_else(|| "ダウンロード先を取得できません".to_string())?;

    let parts = Array::of1(&JsValue::from_str(contents));
    let options = BlobPropertyBag::new();
    options.set_type(mime_type);
    let blob = Blob::new_with_str_sequence_and_options(&parts, &options)
        .map_err(|error| format!("ファイルを作成できません: {error:?}"))?;
    let object_url = Url::create_object_url_with_blob(&blob)
        .map_err(|error| format!("ダウンロードURLを作成できません: {error:?}"))?;

    let anchor = document
        .create_element("a")
        .map_err(|error| format!("ダウンロードリンクを作成できません: {error:?}"))?
        .dyn_into::<HtmlAnchorElement>()
        .map_err(|_| "ダウンロードリンクの形式が正しくありません".to_string())?;

    anchor.set_href(&object_url);
    anchor.set_download(filename);
    body.append_child(&anchor)
        .map_err(|error| format!("ダウンロードリンクを配置できません: {error:?}"))?;
    anchor.click();
    anchor.remove();

    Url::revoke_object_url(&object_url)
        .map_err(|error| format!("一時URLを破棄できません: {error:?}"))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_solve(comment: &str) -> Solve {
        Solve {
            id: 1,
            time_ms: 12_340,
            scramble: "R U R'".to_string(),
            puzzle_key: "333".to_string(),
            session_id: "default".to_string(),
            comment: comment.to_string(),
            penalty: Penalty::None,
            timestamp_ms: 1_700_000_000_000,
            split_times_ms: Vec::new(),
        }
    }

    #[test]
    fn csv_includes_japanese_comment_and_formatted_time() {
        let csv = csv_document(&[sample_solve("初回")], "メイン");
        assert!(csv.contains("12.34"));
        assert!(csv.contains("初回"));
        assert!(csv.contains("メイン"));
        assert!(csv.starts_with('\u{FEFF}'));
    }

    #[test]
    fn csv_includes_phase_split_durations() {
        let mut entry = sample_solve("");
        entry.split_times_ms = vec![3_000, 8_000];
        let csv = csv_document(&[entry], "メイン");
        assert!(csv.contains("3.00 / 5.00 / 4.34"));
    }

    #[test]
    fn csv_neutralizes_spreadsheet_formula_prefixes() {
        let csv =
            csv_document(&[sample_solve("=HYPERLINK(\"https://example.invalid\")")], "メイン");
        assert!(csv.contains("'=HYPERLINK"));
    }

    #[test]
    fn csv_round_trip_parses_quoted_commas_quotes_newlines_and_splits() {
        let mut entry = sample_solve("最初の行, \"引用\"\n2行目");
        entry.split_times_ms = vec![3_000, 8_000];
        let csv = csv_document(&[entry.clone()], "朝,夜");
        let imported = parse_csv_document(&csv).expect("Sora CSV should parse");

        assert_eq!(imported.session_name, "朝,夜");
        assert_eq!(imported.puzzle_key, "333");
        assert_eq!(imported.solves.len(), 1);
        assert_eq!(imported.solves[0].scramble, entry.scramble);
        assert_eq!(imported.solves[0].comment, entry.comment);
        assert_eq!(imported.solves[0].time_ms, entry.time_ms);
        assert_eq!(imported.solves[0].timestamp_ms, entry.timestamp_ms);
        assert_eq!(imported.solves[0].split_times_ms, vec![3_000, 8_000]);
    }

    #[test]
    fn csv_round_trip_preserves_plus_two_and_formula_prefixed_comment() {
        let mut entry = sample_solve("=2+2");
        entry.penalty = Penalty::PlusTwo;
        let csv = csv_document(&[entry], "Main");
        let imported = parse_csv_document(&csv).expect("plus-two CSV should parse");
        assert_eq!(imported.solves[0].penalty, Penalty::PlusTwo);
        assert_eq!(imported.solves[0].comment, "=2+2");
    }

    #[test]
    fn csv_round_trip_preserves_dnf_with_zero_raw_time() {
        let mut entry = sample_solve("DNF test");
        entry.time_ms = 0;
        entry.penalty = Penalty::Dnf;
        let csv = csv_document(&[entry], "Main");
        let imported = parse_csv_document(&csv).expect("DNF CSV should parse");
        assert_eq!(imported.solves[0].penalty, Penalty::Dnf);
        assert_eq!(imported.solves[0].time_ms, 0);
    }

    #[test]
    fn csv_parser_rejects_invalid_quotes_and_mixed_puzzles() {
        let mut invalid = csv_document(&[sample_solve("")], "Main");
        invalid.push_str("\"unfinished");
        assert!(parse_csv_document(&invalid).is_err());

        let mut mixed = csv_document(&[sample_solve("")], "Main");
        let second = sample_solve("");
        let mut second_csv = csv_document(&[second], "Main");
        second_csv = second_csv.lines().skip(1).collect::<Vec<_>>().join("\n");
        second_csv = second_csv.replacen("\"333\"", "\"222\"", 1);
        mixed.push_str(&second_csv);
        assert!(parse_csv_document(&mixed).is_err());
    }

    #[test]
    fn csv_parser_rejects_unknown_puzzles_and_malformed_columns() {
        let mut unknown = csv_document(&[sample_solve("")], "Main");
        unknown = unknown.replacen("\"333\"", "\"pll\"", 1);
        assert!(parse_csv_document(&unknown).is_err());

        let malformed = "No.,Session,Event\n1,Main,333\n";
        assert!(parse_csv_document(malformed).is_err());
    }

    #[test]
    fn twisty_timer_import_reads_semicolon_rows_and_groups_categories() {
        let raw = concat!(
            "Puzzle,Category,Time(millis),Date(millis),Scramble,Penalty,Comment\n",
            "\"333\";\"Normal\";\"122170\";\"1609701323544\";\"R U R'\";\"0\";\"first, solve\"\n",
            "\"333\";\"Normal\";\"156540\";\"1609703651758\";\"F' U2 F'\";\"2000\";\"plus two\"\n",
            "\"222\";\"One Hand\";\"4500\";\"1609704000000\";\"R U\";\"-1\";\"DNF\"\n"
        );
        let imported =
            parse_twisty_timer_csv(raw, 1_800_000_000_000).expect("Twisty Timer CSV should import");
        assert_eq!(imported.sessions.len(), 2);
        assert_eq!(imported.sessions[0].name, "Normal (333)");
        assert_eq!(imported.sessions[1].name, "One Hand (222)");
        assert_eq!(imported.solves.len(), 3);
        assert_eq!(imported.solves[0].time_ms, 122_170);
        assert_eq!(imported.solves[0].comment, "first, solve");
        assert_eq!(imported.solves[1].penalty, Penalty::PlusTwo);
        assert_eq!(imported.solves[2].penalty, Penalty::Dnf);
        assert_eq!(imported.solves[2].puzzle_key, "222");
    }

    #[test]
    fn twisty_timer_import_rejects_unknown_penalties_and_puzzles() {
        let unknown_penalty = concat!(
            "Puzzle,Category,Time(millis),Date(millis),Scramble,Penalty,Comment\n",
            "\"333\";\"Normal\";\"10000\";\"1700000000000\";\"R U\";\"123\";\"\"\n"
        );
        assert!(parse_twisty_timer_csv(unknown_penalty, 1_800_000_000_000).is_err());

        let unknown_puzzle = concat!(
            "Puzzle,Category,Time(millis),Date(millis),Scramble,Penalty,Comment\n",
            "\"pll\";\"Normal\";\"10000\";\"1700000000000\";\"R U\";\"0\";\"\"\n"
        );
        assert!(parse_twisty_timer_csv(unknown_puzzle, 1_800_000_000_000).is_err());
    }

    #[test]
    fn cstimer_import_preserves_sessions_times_penalties_and_dates() {
        let raw = r#"{
            "session1": [
                [[0, 12345], "R U R'", "first", 1700000000],
                [[2000, 23456], "L U L'", "plus two", 1700000001],
                [[-1, 34567], "F U F'", "dnf", 1700000002]
            ],
            "session2": [
                [[0, 45678], "R U R'", "blindfold", 1700000003]
            ],
            "properties": {
                "sessionData": "{\"1\":{\"name\":\"Main\",\"opt\":{},\"rank\":1},\"2\":{\"name\":\"BLD\",\"opt\":{\"scrType\":\"333ni\"},\"rank\":2}}"
            }
        }"#;

        let imported =
            parse_cstimer_json(raw, 1_800_000_000_000).expect("csTimer JSON should import");
        assert_eq!(imported.sessions.len(), 2);
        assert_eq!(imported.sessions[0].name, "Main");
        assert_eq!(imported.sessions[1].name, "BLD");
        assert_eq!(imported.solves.len(), 4);
        assert_eq!(imported.solves[0].puzzle_key, "333");
        assert_eq!(imported.solves[0].time_ms, 12_345);
        assert_eq!(imported.solves[1].penalty, Penalty::PlusTwo);
        assert_eq!(imported.solves[2].penalty, Penalty::Dnf);
        assert_eq!(imported.solves[3].puzzle_key, "333ni");
        assert_eq!(imported.solves[0].timestamp_ms, 1_700_000_000_000);
        assert_eq!(imported.missing_timestamps, 0);
    }

    #[test]
    fn cstimer_import_accepts_more_than_two_thousand_solves() {
        let solve = serde_json::json!([[0, 10_000], "R U R'", "", 1_700_000_000]);
        let raw = serde_json::json!({
            "session1": vec![solve; 2_001]
        })
        .to_string();

        let imported = parse_cstimer_json(&raw, 1_800_000_000_000)
            .expect("more than 2,000 solves should be accepted");
        assert_eq!(imported.solves.len(), 2_001);
    }

    #[test]
    fn version_two_backup_includes_rgb_settings_but_not_background_image() {
        let mut preferences = Preferences::default();
        preferences.background_color = "#1234ab".to_string();
        preferences.timer_background = Some("data:image/png;base64,local-only".to_string());

        let json = backup_json_with_preferences(
            &[],
            &[Session { id: "default".to_string(), name: "Main".to_string(), created_at_ms: 0 }],
            "default",
            "333",
            &[],
            &[],
            &preferences,
        )
        .expect("version two backup should serialize");

        let value: serde_json::Value =
            serde_json::from_str(&json).expect("backup should be valid JSON");
        assert_eq!(value["version"], 2);
        assert_eq!(value["preferences"]["palette"]["background"]["r"], 18);
        assert_eq!(value["preferences"]["palette"]["background"]["g"], 52);
        assert_eq!(value["preferences"]["palette"]["background"]["b"], 171);
        assert!(value["preferences"].get("timer_background").is_none());
    }

    #[test]
    fn cstimer_import_defaults_missing_scramble_type_to_three_by_three() {
        let raw = r#"{
            "session1": [[[0, 10000], "R U R'", "", null]],
            "properties": {"sessionData": {"1": {"name": "Default", "rank": 1}}}
        }"#;
        let imported = parse_cstimer_json(raw, 1_800_000_000_000)
            .expect("default csTimer session should be treated as 3x3");
        assert_eq!(imported.solves[0].puzzle_key, "333");
        assert_eq!(imported.solves[0].timestamp_ms, 1_800_000_000_000);
        assert_eq!(imported.missing_timestamps, 1);
    }

    #[test]
    fn cstimer_import_rejects_unsupported_scramble_types() {
        let raw = r#"{
            "session1": [[[0, 10000], "R U R'", "", 1700000000]],
            "properties": {"sessionData": "{\"1\":{\"name\":\"PLL\",\"opt\":{\"scrType\":\"pll\"}}}"}
        }"#;
        assert!(parse_cstimer_json(raw, 1_800_000_000_000).is_err());
    }

    #[test]
    fn algorithm_csv_round_trip_preserves_notes_and_review_history() {
        let algorithms = vec![SavedAlgorithm {
            id: "algorithm-1".to_string(),
            name: "Sune, right".to_string(),
            category: "OLL".to_string(),
            puzzle_key: "333".to_string(),
            algorithm: "R U R' U R U2 R'".to_string(),
            notes: "line one, \"quoted\"\nline two".to_string(),
            created_at_ms: 1_700_000_000_000,
            last_practiced_at_ms: Some(1_700_000_100_000),
            due_at_ms: 1_700_086_500_000,
            repetitions: 3,
            interval_days: 8,
            review_count: 5,
            again_count: 2,
            hard_count: 1,
            good_count: 1,
            easy_count: 1,
            practice_attempts: 3,
            practice_total_time_ms: 5_500,
            practice_best_time_ms: Some(1_500),
            practice_last_time_ms: Some(2_000),
        }];
        let csv = algorithm_csv_document(&algorithms);
        let imported = parse_algorithm_csv_document(&csv, 1_800_000_000_000)
            .expect("algorithm CSV should parse");
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].name, algorithms[0].name);
        assert_eq!(imported[0].notes, algorithms[0].notes);
        assert_eq!(imported[0].review_count, 5);
        assert_eq!(imported[0].again_count, 2);
        assert_eq!(imported[0].easy_count, 1);
        assert_eq!(imported[0].last_practiced_at_ms, algorithms[0].last_practiced_at_ms);
        assert_eq!(imported[0].practice_attempts, 3);
        assert_eq!(imported[0].practice_total_time_ms, 5_500);
        assert_eq!(imported[0].practice_best_time_ms, Some(1_500));
        assert_eq!(imported[0].practice_last_time_ms, Some(2_000));
        assert_ne!(imported[0].id, algorithms[0].id);
    }

    #[test]
    fn algorithm_csv_rejects_invalid_algorithms_and_inconsistent_review_counts() {
        let invalid = concat!(
            "Name,Category,Puzzle,Algorithm,Notes,Created At (ms),Last Practiced At (ms),Due At (ms),Repetitions,Interval Days,Review Count,Again Count,Hard Count,Good Count,Easy Count\n",
            "\"Bad\",\"OLL\",\"333\",\"not-a-move\",\"\",\"1700000000000\",\"\",\"1700000000000\",\"0\",\"0\",\"0\",\"0\",\"0\",\"0\",\"0\"\n"
        );
        assert!(parse_algorithm_csv_document(invalid, 1_800_000_000_000).is_err());

        let inconsistent = concat!(
            "Name,Category,Puzzle,Algorithm,Notes,Created At (ms),Last Practiced At (ms),Due At (ms),Repetitions,Interval Days,Review Count,Again Count,Hard Count,Good Count,Easy Count\n",
            "\"Sune\",\"OLL\",\"333\",\"R U R' U R U2 R'\",\"\",\"1700000000000\",\"\",\"1700000000000\",\"0\",\"0\",\"1\",\"2\",\"0\",\"0\",\"0\"\n"
        );
        assert!(parse_algorithm_csv_document(inconsistent, 1_800_000_000_000).is_err());
    }

    #[test]
    fn backup_keeps_selected_session_and_event() {
        let sessions = vec![Session {
            id: "default".to_string(),
            name: "メイン".to_string(),
            created_at_ms: 0,
        }];
        let saved = vec![SavedScramble {
            id: "saved-1".to_string(),
            name: "練習用".to_string(),
            puzzle_key: "333".to_string(),
            algorithm: "R U R'".to_string(),
            created_at_ms: 10,
        }];
        let algorithms = vec![SavedAlgorithm {
            id: "algorithm-1".to_string(),
            name: "Sune".to_string(),
            category: "OLL".to_string(),
            puzzle_key: "333".to_string(),
            algorithm: "R U R' U R U2 R'".to_string(),
            notes: "右前にケースを置く".to_string(),
            created_at_ms: 20,
            last_practiced_at_ms: None,
            due_at_ms: 20,
            repetitions: 0,
            interval_days: 0,
            review_count: 4,
            again_count: 1,
            hard_count: 1,
            good_count: 1,
            easy_count: 1,
            practice_attempts: 2,
            practice_total_time_ms: 3_500,
            practice_best_time_ms: Some(1_500),
            practice_last_time_ms: Some(2_000),
        }];
        let json =
            backup_json(&[sample_solve("")], &sessions, "default", "333", &saved, &algorithms)
                .expect("backup should serialize");
        let restored: BackupDocument =
            serde_json::from_str(&json).expect("backup should deserialize");
        assert_eq!(restored.active_session_id, "default");
        assert_eq!(restored.active_puzzle_key, "333");
        assert_eq!(restored.solves.len(), 1);
        assert_eq!(restored.saved_scrambles, saved);
        assert_eq!(restored.saved_algorithms, algorithms);
    }
}
