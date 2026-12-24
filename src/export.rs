use crate::models::{BackupDocument, Penalty, SavedScramble, Session, Solve};
use crate::timer;

/// Builds a versioned JSON backup containing every event and practice session.
pub fn backup_json(
    solves: &[Solve],
    sessions: &[Session],
    active_session_id: &str,
    active_puzzle_key: &str,
    saved_scrambles: &[SavedScramble],
) -> Result<String, String> {
    let backup = BackupDocument {
        version: 1,
        solves: solves.to_vec(),
        sessions: sessions.to_vec(),
        active_session_id: active_session_id.to_string(),
        active_puzzle_key: active_puzzle_key.to_string(),
        saved_scrambles: saved_scrambles.to_vec(),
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
        csv.push_str(
            &fields
                .iter()
                .map(|field| csv_escape(field))
                .collect::<Vec<_>>()
                .join(","),
        );
        csv.push_str("\r\n");
    }

    csv
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CsvImportDocument {
    pub session_name: String,
    pub puzzle_key: String,
    pub solves: Vec<Solve>,
}

fn parse_csv_rows(raw: &str) -> Result<Vec<Vec<String>>, String> {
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

        if quote_closed && !matches!(character, ',' | '\r' | '\n') {
            return Err("CSVの引用符の後に不正な文字があります".to_string());
        }

        match character {
            '"' if field.is_empty() && !quote_closed => inside_quotes = true,
            '"' => return Err("CSVの引用符の位置が正しくありません".to_string()),
            ',' => {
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
        "No.", "Session", "Event", "Time (ms)", "Formatted Time",
        "Penalty", "Scramble", "Comment", "Timestamp (ms)", "Phase Splits",
    ];
    if rows.remove(0).iter().map(String::as_str).collect::<Vec<_>>() != header {
        return Err("SoraのCSV形式ではありません。ヘッダーを確認してください".to_string());
    }
    if rows.is_empty() {
        return Err("CSVに試技記録がありません".to_string());
    }
    if rows.len() > 2_000 {
        return Err("一度に読み込める記録は2,000件までです".to_string());
    }

    let mut session_name = None::<String>;
    let mut puzzle_key = None::<String>;
    let mut solves = Vec::with_capacity(rows.len());

    for (row_index, fields) in rows.into_iter().enumerate() {
        let line_number = row_index + 2;
        if fields.len() != 10 {
            return Err(format!("{}行目の列数が正しくありません", line_number));
        }

        let _number = fields[0].parse::<usize>()
            .map_err(|_| format!("{}行目の試技番号が正しくありません", line_number))?;
        let current_session = fields[1].trim();
        if current_session.is_empty() {
            return Err(format!("{}行目のセッション名が空です", line_number));
        }
        let current_puzzle = fields[2].trim();
        if !crate::scramble::PUZZLES.iter().any(|puzzle| puzzle.key == current_puzzle) {
            return Err(format!("{}行目の種目「{}」には対応していません", line_number, current_puzzle));
        }
        let time_ms = fields[3].parse::<u64>()
            .map_err(|_| format!("{}行目のタイムが正しくありません", line_number))?;
        let penalty = match fields[5].trim() {
            "" | "OK" => Penalty::None,
            "+2" => Penalty::PlusTwo,
            "DNF" => Penalty::Dnf,
            _ => return Err(format!("{}行目のペナルティが正しくありません", line_number)),
        };
        if time_ms == 0 && penalty != Penalty::Dnf {
            return Err(format!("{}行目のタイムが0です", line_number));
        }
        let timestamp_ms = fields[8].parse::<u64>()
            .map_err(|_| format!("{}行目の日時が正しくありません", line_number))?;
        if timestamp_ms == 0 {
            return Err(format!("{}行目の日時が0です", line_number));
        }

        let mut split_times_ms = Vec::new();
        if !fields[9].trim().is_empty() {
            let mut cumulative = 0_u64;
            for segment in fields[9].split(" / ") {
                let duration = timer::parse_time_ms(segment.trim())
                    .map_err(|_| format!("{}行目の区間タイムが正しくありません", line_number))?;
                if duration == 0 {
                    return Err(format!("{}行目に0秒の区間があります", line_number));
                }
                cumulative = cumulative.checked_add(duration)
                    .ok_or_else(|| format!("{}行目の区間タイムが大きすぎます", line_number))?;
                if cumulative >= time_ms {
                    return Err(format!("{}行目の区間合計が試技タイム以上です", line_number));
                }
                split_times_ms.push(cumulative);
            }
        }

        let current_session = current_session.to_string();
        let current_puzzle = current_puzzle.to_string();
        if session_name.as_ref().is_some_and(|name| name != &current_session) {
            return Err("複数セッションが含まれています。セッションごとにCSVを分けてください".to_string());
        }
        if puzzle_key.as_ref().is_some_and(|key| key != &current_puzzle) {
            return Err("複数の種目が含まれています。種目ごとにCSVを分けてください".to_string());
        }
        session_name.get_or_insert(current_session);
        puzzle_key.get_or_insert(current_puzzle.clone());

        solves.push(Solve {
            id: 0,
            time_ms,
            scramble: fields[6].clone(),
            puzzle_key: current_puzzle,
            session_id: String::new(),
            comment: fields[7].clone(),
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

#[cfg(target_arch = "wasm32")]
pub fn download_text(filename: &str, mime_type: &str, contents: &str) -> Result<(), String> {
    use js_sys::Array;
    use wasm_bindgen::{JsCast, JsValue};
    use web_sys::{Blob, BlobPropertyBag, HtmlAnchorElement, Url};

    let window = web_sys::window().ok_or_else(|| "ブラウザーを利用できません".to_string())?;
    let document = window
        .document()
        .ok_or_else(|| "ドキュメントを利用できません".to_string())?;
    let body = document
        .body()
        .ok_or_else(|| "ダウンロード先を取得できません".to_string())?;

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
        let csv = csv_document(&[sample_solve("=HYPERLINK(\"https://example.invalid\")")], "メイン");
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
        second_csv = second_csv.replacen("\\"333\\"", "\\"222\\"", 1);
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
        let json = backup_json(&[sample_solve("")], &sessions, "default", "333", &saved)
            .expect("backup should serialize");
        let restored: BackupDocument =
            serde_json::from_str(&json).expect("backup should deserialize");
        assert_eq!(restored.active_session_id, "default");
        assert_eq!(restored.active_puzzle_key, "333");
        assert_eq!(restored.solves.len(), 1);
        assert_eq!(restored.saved_scrambles, saved);
    }
}
