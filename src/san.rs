//! Шахматная нотация: генерация SAN и разбор пользовательского ввода.

use crate::board::{file_of, rank_of, sq_name, Color, PieceKind, Position, Sq};
use crate::moves::{generate_legal, is_capture, make_move, Move};
use crate::rules::in_check;

/// SAN хода в позиции `pos`: «Nf3», «exd5», «O-O», «e8=Q+».
pub fn move_to_san(pos: &Position, mv: &Move) -> String {
    let piece = match pos.squares[mv.from as usize] {
        Some(p) => p,
        None => return String::new(),
    };
    let mut san = String::new();

    if piece.kind == PieceKind::King && mv.is_castle() {
        san.push_str(if file_of(mv.to) == 6 { "O-O" } else { "O-O-O" });
    } else {
        if piece.kind != PieceKind::Pawn {
            san.push(piece.kind.char().to_ascii_uppercase());
            san.push_str(&disambiguate(pos, mv));
        }
        if is_capture(pos, mv) {
            // Пешечный захват в SAN обязан начинаться с файла: exd5, а не xd5.
            if piece.kind == PieceKind::Pawn {
                san.push((b'a' + file_of(mv.from) as u8) as char);
            }
            san.push('x');
        }
        san.push_str(&sq_name(mv.to));
        if let Some(p) = mv.promo {
            san.push('=');
            san.push(p.char().to_ascii_uppercase());
        }
    }

    // Шах или мат.
    let np = make_move(pos, mv);
    if in_check(&np, np.turn) {
        if generate_legal(&np).is_empty() {
            san.push('#');
        } else {
            san.push('+');
        }
    }
    san
}

/// Дисambiguация: файл, ранг или полный квадрат, если ходов несколько.
fn disambiguate(pos: &Position, mv: &Move) -> String {
    let piece = match pos.squares[mv.from as usize] {
        Some(p) => p,
        None => return String::new(),
    };
    let mut any = false;
    let mut same_file = false;
    let mut same_rank = false;
    for other in generate_legal(pos) {
        if other.from == mv.from && other.to == mv.to {
            continue;
        }
        let op = match pos.squares[other.from as usize] {
            Some(p) => p,
            None => continue,
        };
        if op.kind != piece.kind || other.to != mv.to {
            continue;
        }
        any = true;
        if file_of(other.from) == file_of(mv.from) {
            same_file = true;
        }
        if rank_of(other.from) == rank_of(mv.from) {
            same_rank = true;
        }
    }
    if !any {
        return String::new();
    }
    if !same_file {
        return ((b'a' + file_of(mv.from) as u8) as char).to_string();
    }
    if !same_rank {
        return (rank_of(mv.from) + 1).to_string();
    }
    sq_name(mv.from)
}

/// Нормализация пользовательского ввода: без пробелов, нижний регистр, «0-0» → «o-o»,
/// отбрасываются суффиксы шаха и мата («Bxf7+» → «bxf7»).
fn normalize(input: &str) -> String {
    input
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '+' && *c != '#')
        .map(|c| if c == '0' { 'o' } else { c })
        .collect()
}

/// Все строки, которыми можно записать ход.
fn aliases(pos: &Position, mv: &Move) -> Vec<String> {
    let san = move_to_san(pos, mv);
    let mut out = vec![
        san.to_lowercase(),
        san.replace('x', "").to_lowercase(),
        san.replace('=', "").to_lowercase(),
        mv.uci().to_lowercase(),
    ];
    // Варианты без суффиксов шаха/мата: «bxf7+» → «bxf7».
    for base in [san.clone(), san.replace('x', ""), san.replace('=', "")] {
        let trimmed = base.trim_end_matches(['+', '#']).to_lowercase();
        if trimmed != base.to_lowercase() {
            out.push(trimmed);
        }
    }
    let uci = mv.uci().to_lowercase();
    if uci.len() == 5 {
        out.push(uci[..4].to_string());
    }
    out.sort();
    out.dedup();
    out
}

/// Разобрать ввод пользователя (SAN или UCI) в ход.
pub fn parse_move(pos: &Position, input: &str) -> Result<Move, String> {
    let norm = normalize(input);
    if norm.is_empty() {
        return Err("пустой ход".to_string());
    }
    for mv in generate_legal(pos) {
        if aliases(pos, &mv).contains(&norm) {
            return Ok(mv);
        }
    }
    Err(format!("ход «{}» невозможен", input.trim()))
}

/// Есть ли на доске фигура, которой можно пойти? (для подсказок «выберите фигуру»)
pub fn find_piece(pos: &Position, sq: Sq, color: Color) -> bool {
    matches!(pos.squares[sq as usize], Some(p) if p.color == color)
}
