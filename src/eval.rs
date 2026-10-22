//! Оценка позиции: материал, piece-square tables, пешечная структура, подвижность.

use crate::board::{file_of, make_sq, rank_of, Color, PieceKind, Position, Sq};
use crate::rules::{BISHOP_OFFSETS, KNIGHT_OFFSETS, QUEEN_OFFSETS, ROOK_OFFSETS};

/// Таблицы записаны от 8-го ранга к 1-му (как в книгах), индекс = (7-rank)*8+file для белых.
const PAWN_TABLE: [i32; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0, //
    50, 50, 50, 50, 50, 50, 50, 50, //
    10, 10, 20, 30, 30, 20, 10, 10, //
    5, 5, 10, 25, 25, 10, 5, 5, //
    0, 0, 0, 20, 20, 0, 0, 0, //
    5, -5, -10, 0, 0, -10, -5, 5, //
    5, 10, 10, -20, -20, 10, 10, 5, //
    0, 0, 0, 0, 0, 0, 0, 0,
];

const KNIGHT_TABLE: [i32; 64] = [
    -50, -40, -30, -30, -30, -30, -40, -50, //
    -40, -20, 0, 0, 0, 0, -20, -40, //
    -30, 0, 10, 15, 15, 10, 0, -30, //
    -30, 5, 15, 20, 20, 15, 5, -30, //
    -30, 0, 15, 20, 20, 15, 0, -30, //
    -30, 5, 10, 15, 15, 10, 5, -30, //
    -40, -20, 0, 5, 5, 0, -20, -40, //
    -50, -40, -30, -30, -30, -30, -40, -50,
];

const BISHOP_TABLE: [i32; 64] = [
    -20, -10, -10, -10, -10, -10, -10, -20, //
    -10, 0, 0, 0, 0, 0, 0, -10, //
    -10, 0, 5, 10, 10, 5, 0, -10, //
    -10, 5, 5, 10, 10, 5, 5, -10, //
    -10, 0, 10, 10, 10, 10, 0, -10, //
    -10, 10, 10, 10, 10, 10, 10, -10, //
    -10, 5, 0, 0, 0, 0, 5, -10, //
    -20, -10, -10, -10, -10, -10, -10, -20,
];

const ROOK_TABLE: [i32; 64] = [
    0, 0, 0, 0, 0, 0, 0, 0, //
    5, 10, 10, 10, 10, 10, 10, 5, //
    -5, 0, 0, 0, 0, 0, 0, -5, //
    -5, 0, 0, 0, 0, 0, 0, -5, //
    -5, 0, 0, 0, 0, 0, 0, -5, //
    -5, 0, 0, 0, 0, 0, 0, -5, //
    -5, 0, 0, 0, 0, 0, 0, -5, //
    0, 0, 0, 5, 5, 0, 0, 0,
];

const QUEEN_TABLE: [i32; 64] = [
    -20, -10, -10, -5, -5, -10, -10, -20, //
    -10, 0, 0, 0, 0, 0, 0, -10, //
    -10, 0, 5, 5, 5, 5, 0, -10, //
    -5, 0, 5, 5, 5, 5, 0, -5, //
    0, 0, 5, 5, 5, 5, 0, -5, //
    -10, 5, 5, 5, 5, 5, 0, -10, //
    -10, 0, 5, 0, 0, 0, 0, -10, //
    -20, -10, -10, -5, -5, -10, -10, -20,
];

const KING_TABLE: [i32; 64] = [
    -30, -40, -40, -50, -50, -40, -40, -30, //
    -30, -40, -40, -50, -50, -40, -40, -30, //
    -30, -40, -40, -50, -50, -40, -40, -30, //
    -30, -40, -40, -50, -50, -40, -40, -30, //
    -20, -30, -30, -40, -40, -30, -30, -20, //
    -10, -20, -20, -20, -20, -20, -20, -10, //
    20, 20, 0, 0, 0, 0, 20, 20, //
    20, 30, 10, 0, 0, 10, 30, 20,
];

/// Бонус за проходную пешку (индекс — «глубина» пешки: для белых 0 = 2-й ранг).
const PASSED_PAWN_BONUS: [i32; 8] = [0, 5, 10, 20, 35, 60, 100, 0];

const BISHOP_PAIR_BONUS: i32 = 30;
const DOUBLED_PAWN_PENALTY: i32 = 12;
const ISOLATED_PAWN_PENALTY: i32 = 15;
const KING_SHIELD_BONUS: i32 = 8;

/// Значение фигуры на квадрате по piece-square table, всегда от точки зрения белых.
/// Для чёрных берётся зеркальная клетка и значение меняет знак.
fn pst(kind: PieceKind, color: Color, sq: Sq) -> i32 {
    let file = file_of(sq);
    let rank = rank_of(sq);
    let idx = if color == Color::White {
        (7 - rank) * 8 + file
    } else {
        rank * 8 + file
    };
    let value = match kind {
        PieceKind::Pawn => PAWN_TABLE[idx],
        PieceKind::Knight => KNIGHT_TABLE[idx],
        PieceKind::Bishop => BISHOP_TABLE[idx],
        PieceKind::Rook => ROOK_TABLE[idx],
        PieceKind::Queen => QUEEN_TABLE[idx],
        PieceKind::King => KING_TABLE[idx],
    };
    if color == Color::White {
        value
    } else {
        -value
    }
}

/// Оценка позиции от точки зрения белых (в центах пешки). Больше — лучше для белых.
pub fn evaluate_white(pos: &Position) -> i32 {
    let mut score = 0;
    let mut bishop_count = [0usize; 2];
    let mut king_sq = [None; 2];
    let mut white_pawns: Vec<(usize, usize)> = Vec::new();
    let mut black_pawns: Vec<(usize, usize)> = Vec::new();

    for (sq, piece) in pos.pieces() {
        let c = piece.color.index();
        let sign = if c == 0 { 1 } else { -1 };
        score += sign * piece.kind.value() + pst(piece.kind, piece.color, sq);
        match piece.kind {
            PieceKind::Pawn => {
                if c == 0 {
                    white_pawns.push((file_of(sq), rank_of(sq)));
                } else {
                    black_pawns.push((file_of(sq), rank_of(sq)));
                }
            }
            PieceKind::Bishop => bishop_count[c] += 1,
            PieceKind::King => king_sq[c] = Some(sq),
            _ => {}
        }
    }

    if bishop_count[0] >= 2 && bishop_count[1] < 2 {
        score += BISHOP_PAIR_BONUS;
    }
    if bishop_count[1] >= 2 && bishop_count[0] < 2 {
        score -= BISHOP_PAIR_BONUS;
    }

    // Пешечная структура: сдвоенные, изолированные, проходные.
    for c in 0..2 {
        let sign = if c == 0 { 1 } else { -1 };
        let own: &Vec<(usize, usize)> = if c == 0 { &white_pawns } else { &black_pawns };
        let enemy: &Vec<(usize, usize)> = if c == 0 { &black_pawns } else { &white_pawns };

        for &(file, rank) in own.iter() {
            let same_file = own.iter().filter(|(f, _)| *f == file).count() as i32;
            if same_file > 1 {
                score -= sign * DOUBLED_PAWN_PENALTY * (same_file - 1);
            }
            let left = own.iter().any(|(f, _)| *f + 1 == file);
            let right = own.iter().any(|(f, _)| *f == file + 1);
            if !left && !right {
                score -= sign * ISOLATED_PAWN_PENALTY;
            }
            let passed = !enemy.iter().any(|(f, r)| {
                (*f + 1 == file || *f == file || *f == file + 1)
                    && (if c == 0 { *r > rank } else { *r < rank })
            });
            if passed {
                let idx = if c == 0 { rank } else { 7 - rank };
                score += sign * PASSED_PAWN_BONUS[idx.min(7)];
            }
        }
    }

    // Подвижность.
    for (sq, piece) in pos.pieces() {
        let sign = if piece.color == Color::White { 1 } else { -1 };
        match piece.kind {
            PieceKind::Knight => score += sign * mobility(pos, sq, &KNIGHT_OFFSETS) * 4,
            PieceKind::Bishop => score += sign * mobility_slide(pos, sq, &BISHOP_OFFSETS) * 4,
            PieceKind::Rook => score += sign * mobility_slide(pos, sq, &ROOK_OFFSETS) * 2,
            PieceKind::Queen => score += sign * mobility_slide(pos, sq, &QUEEN_OFFSETS),
            _ => {}
        }
    }

    // Пешечный щит перед королём.
    for (c, king) in king_sq.iter().enumerate() {
        if let Some(ksq) = king {
            let sign = if c == 0 { 1 } else { -1 };
            let kfile = file_of(*ksq) as i32;
            let krank = rank_of(*ksq) as i32;
            let dir = if c == 0 { 1 } else { -1 };
            for df in [-1, 0, 1] {
                let f = kfile + df;
                let r = krank + dir;
                if !(0..8).contains(&f) || !(0..8).contains(&r) {
                    continue;
                }
                let sq = make_sq(f as usize, r as usize);
                if let Some(p) = pos.squares[sq as usize] {
                    if p.color.index() == c && p.kind == PieceKind::Pawn {
                        score += sign * KING_SHIELD_BONUS;
                    }
                }
            }
        }
    }

    score
}

/// Оценка от точки зрения стороны, которая ходит.
pub fn evaluate(pos: &Position) -> i32 {
    let w = evaluate_white(pos);
    if pos.turn == Color::White {
        w
    } else {
        -w
    }
}

fn mobility(pos: &Position, sq: Sq, offsets: &[i32]) -> i32 {
    let owner = pos.squares[sq as usize].map(|p| p.color);
    let mut count = 0;
    for &d in offsets {
        let t = sq as i32 + d;
        if !crate::board::on_board(t) {
            continue;
        }
        if let Some(p) = pos.squares[t as usize] {
            if Some(p.color) == owner {
                continue;
            }
        }
        count += 1;
    }
    count
}

fn mobility_slide(pos: &Position, sq: Sq, offsets: &[i32]) -> i32 {
    let owner = pos.squares[sq as usize].map(|p| p.color);
    let mut count = 0;
    for &d in offsets {
        let mut t = sq as i32 + d;
        while crate::board::on_board(t) {
            if let Some(p) = pos.squares[t as usize] {
                if Some(p.color) != owner {
                    count += 1;
                }
                break;
            }
            count += 1;
            t += d;
        }
    }
    count
}
