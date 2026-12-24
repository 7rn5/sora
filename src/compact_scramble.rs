//! Compact, lossless encoding for whitespace-delimited scramble algorithms.
//!
//! Common cube moves are represented by one byte. Unknown tokens use an escaped
//! UTF-8 representation, so clock, Square-1, and user-defined notation survive.

const MOVE_BASES: &[u8; 16] = b"RLUDFBMESxyzrlub";
const ESCAPE: u8 = 0;

pub fn encode_scramble(scramble: &str) -> Result<Vec<u8>, String> {
    let mut encoded = Vec::with_capacity(scramble.len());
    for token in scramble.split_whitespace() {
        if let Some(code) = encode_move(token) {
            encoded.push(code);
            continue;
        }
        let bytes = token.as_bytes();
        let length = u16::try_from(bytes.len())
            .map_err(|_| "スクランブル内のトークンが長すぎます".to_string())?;
        encoded.push(ESCAPE);
        encoded.extend_from_slice(&length.to_le_bytes());
        encoded.extend_from_slice(bytes);
    }
    Ok(encoded)
}

pub fn decode_scramble(encoded: &[u8]) -> Result<String, String> {
    let mut tokens = Vec::new();
    let mut cursor = 0;
    while cursor < encoded.len() {
        let code = encoded[cursor];
        cursor += 1;
        if code == ESCAPE {
            let length_bytes = encoded
                .get(cursor..cursor + 2)
                .ok_or_else(|| "スクランブルデータが途中で終了しています".to_string())?;
            let length = u16::from_le_bytes([length_bytes[0], length_bytes[1]]) as usize;
            cursor += 2;
            let token_bytes = encoded
                .get(cursor..cursor + length)
                .ok_or_else(|| "スクランブルデータの長さが不正です".to_string())?;
            let token = std::str::from_utf8(token_bytes)
                .map_err(|error| format!("スクランブル文字列が不正です: {error}"))?;
            tokens.push(token.to_string());
            cursor += length;
        } else {
            tokens.push(decode_move(code)?);
        }
    }
    Ok(tokens.join(" "))
}

fn encode_move(token: &str) -> Option<u8> {
    let (body, suffix) = if let Some(body) = token.strip_suffix("2'") {
        (body, 3_u8)
    } else if let Some(body) = token.strip_suffix('2') {
        (body, 1_u8)
    } else if let Some(body) = token.strip_suffix('\'') {
        (body, 2_u8)
    } else {
        (token, 0_u8)
    };
    let (base, wide) = if let Some(base) = body.strip_suffix('w') {
        (base, true)
    } else if let Some(base) = body.strip_suffix('W') {
        (base, true)
    } else {
        (body, false)
    };
    if base.len() != 1 {
        return None;
    }
    let base = *base.as_bytes().first()?;
    let base_index = MOVE_BASES.iter().position(|candidate| *candidate == base)?;
    Some(1 + base_index as u8 * 8 + suffix * 2 + u8::from(wide))
}

fn decode_move(code: u8) -> Result<String, String> {
    if !(1..=128).contains(&code) {
        return Err(format!("未知のスクランブルコードです: {code}"));
    }
    let value = code - 1;
    let base = MOVE_BASES[(value / 8) as usize] as char;
    let suffix = (value % 8) / 2;
    let wide = value % 2 == 1;
    let mut token = String::with_capacity(4);
    token.push(base);
    if wide {
        token.push('w');
    }
    token.push_str(match suffix {
        0 => "",
        1 => "2",
        2 => "'",
        3 => "2'",
        _ => unreachable!(),
    });
    Ok(token)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_moves_round_trip_and_use_one_byte_each() {
        let scramble = "R U R' U' F2 D2 L B' Rw Uw2 x y' M2 r l u b";
        let encoded = encode_scramble(scramble).expect("encode");
        assert_eq!(decode_scramble(&encoded).expect("decode"), scramble);
        assert_eq!(encoded.len(), scramble.split_whitespace().count());
        assert!(encoded.len() < scramble.len());
    }

    #[test]
    fn uncommon_notation_round_trips_without_loss() {
        let scramble = "(1, -3) / U3+ R++ 3Rw2 custom-token";
        let encoded = encode_scramble(scramble).expect("encode");
        assert_eq!(decode_scramble(&encoded).expect("decode"), scramble);
    }

    #[test]
    fn empty_scramble_round_trips() {
        assert_eq!(decode_scramble(&encode_scramble("").expect("encode")).expect("decode"), "");
    }

    #[test]
    fn truncated_escape_is_rejected() {
        assert!(decode_scramble(&[ESCAPE, 2]).is_err());
    }
}
