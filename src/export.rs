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
