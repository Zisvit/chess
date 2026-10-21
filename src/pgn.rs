//! Экспорт и импорт PGN.

use crate::board::Position;
use crate::moves::{make_move, Move};
use crate::san::{move_to_san, parse_move};

/// Собрать PGN по истории ходов.
pub fn to_pgn(start: &Position, moves: &[Move], result: &str) -> String {
    let mut pos = start.clone();
    let mut sans = Vec::with_capacity(moves.len());
    for mv in moves {
        sans.push(move_to_san(&pos, mv));
        pos = make_move(&pos, mv);
    }

    let mut body = String::new();
    for (i, san) in sans.iter().enumerate() {
        if i % 2 == 0 {
            body.push_str(&format!("{}. {}", i / 2 + 1, san));
        } else {
            body.push_str(&format!(" {san}"));
        }
        if i % 2 == 1 {
            body.push('\n');
        }
    }
    if body.is_empty() {
        body.push('*');
    } else {
        if body.ends_with('\n') {
            body.pop();
        }
        body.push(' ');
        body.push_str(result);
    }

    format!(
        "[Event \"Terminal Chess\"]\n[Site \"local\"]\n[Date \"{}\"]\n[Round \"-\"]\n[White \"White\"]\n[Black \"Black\"]\n[Result \"{result}\"]\n\n{body}",
        current_date()
    )
}

/// Текущая дата в формате YYYY.MM.DD.
fn current_date() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}.{m:02}.{d:02}")
}

/// Дата по числу дней от эпохи Unix (алгоритм Howard Hinnant).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Разобрать PGN: вернуть позицию после всех ходов и сами ходы.
pub fn from_pgn(pgn: &str) -> Result<(Position, Vec<Move>), String> {
    let start = Position::start();
    let mut pos = start.clone();
    let mut moves = Vec::new();

    let body: String = pgn
        .lines()
        .filter(|l| !l.trim_start().starts_with('['))
        .collect::<Vec<_>>()
        .join(" ");

    // Выкидываем комментарии {...} и вариации (...); в скобках { } и ( ) могут вкладываться.
    let mut cleaned = String::new();
    let mut depth = 0i32;
    let mut in_comment = false;
    for ch in body.chars() {
        match ch {
            '{' => in_comment = true,
            '}' => in_comment = false,
            '(' if !in_comment => depth += 1,
            ')' if !in_comment => depth -= 1,
            _ if !in_comment && depth == 0 => cleaned.push(ch),
            _ => {}
        }
    }

    for token in cleaned.split_whitespace() {
        let mut rest = token;
        let prefix: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        if !prefix.is_empty() {
            rest = &rest[prefix.len()..];
        }
        if rest.is_empty() {
            continue;
        }
        if matches!(rest, "*" | "1-0" | "0-1" | "1/2-1/2") {
            continue;
        }
        let mv = parse_move(&pos, rest)?;
        moves.push(mv);
        pos = make_move(&pos, &mv);
    }

    Ok((start, moves))
}
