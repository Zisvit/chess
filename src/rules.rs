//! Правила: атаки, шах, мат/пат, недостающий материал.

use crate::board::{file_of, make_sq, rank_of, Color, PieceKind, Position, Sq};

/// Смещения коня в 0x88.
pub const KNIGHT_OFFSETS: [i32; 8] = [33, 31, 18, 14, -33, -31, -18, -14];
/// Смещения короля в 0x88.
pub const KING_OFFSETS: [i32; 8] = [16, -16, 1, -1, 17, 15, -15, -17];
/// Смещения слона в 0x88.
pub const BISHOP_OFFSETS: [i32; 4] = [17, 15, -15, -17];
/// Смещения ладьи в 0x88.
pub const ROOK_OFFSETS: [i32; 4] = [16, -16, 1, -1];
/// Смещения ферзя в 0x88.
pub const QUEEN_OFFSETS: [i32; 8] = [16, -16, 1, -1, 17, 15, -15, -17];

/// Квадрат короля данного цвета.
pub fn king_square(pos: &Position, color: Color) -> Option<Sq> {
    for rank in 0..8 {
        for file in 0..8 {
            let sq = make_sq(file, rank);
            if let Some(p) = pos.squares[sq as usize] {
                if p.kind == PieceKind::King && p.color == color {
                    return Some(sq);
                }
            }
        }
    }
    None
}

/// Атакован ли квадрат `sq` стороной `by`?
pub fn is_square_attacked(pos: &Position, sq: Sq, by: Color) -> bool {
    let s = sq as i32;

    // Пешки: белые бьют с квадрата на +15/+17, чёрные — на -15/-17.
    let pawn_from = if by == Color::White {
        [s - 15, s - 17]
    } else {
        [s + 15, s + 17]
    };
    for from in pawn_from {
        if (0..128).contains(&from) && crate::board::on_board(from) {
            if let Some(p) = pos.squares[from as usize] {
                if p.color == by && p.kind == PieceKind::Pawn {
                    return true;
                }
            }
        }
    }

    // Конь.
    for d in KNIGHT_OFFSETS {
        let t = s + d;
        if crate::board::on_board(t) {
            if let Some(p) = pos.squares[t as usize] {
                if p.color == by && p.kind == PieceKind::Knight {
                    return true;
                }
            }
        }
    }

    // Король.
    for d in KING_OFFSETS {
        let t = s + d;
        if crate::board::on_board(t) {
            if let Some(p) = pos.squares[t as usize] {
                if p.color == by && p.kind == PieceKind::King {
                    return true;
                }
            }
        }
    }

    // Слон и ферзь.
    for d in BISHOP_OFFSETS {
        let mut t = s + d;
        while crate::board::on_board(t) {
            if let Some(p) = pos.squares[t as usize] {
                if p.color == by && (p.kind == PieceKind::Bishop || p.kind == PieceKind::Queen) {
                    return true;
                }
                break;
            }
            t += d;
        }
    }

    // Ладья и ферзь.
    for d in ROOK_OFFSETS {
        let mut t = s + d;
        while crate::board::on_board(t) {
            if let Some(p) = pos.squares[t as usize] {
                if p.color == by && (p.kind == PieceKind::Rook || p.kind == PieceKind::Queen) {
                    return true;
                }
                break;
            }
            t += d;
        }
    }

    false
}

/// Под шахом ли сторона `color`?
pub fn in_check(pos: &Position, color: Color) -> bool {
    match king_square(pos, color) {
        Some(k) => is_square_attacked(pos, k, color.opposite()),
        None => true, // некорректная позиция: считаем шах
    }
}

/// Недостаточный материал для мата: K-K, K+пешка/конь/слон-K, K+B-K+B (одноцветные слоны).
pub fn insufficient_material(pos: &Position) -> bool {
    // counts[color][kind.index()]: пешка, конь, слон, ладья, ферзь, король.
    let mut counts = [[0usize; 6]; 2];
    for (_, p) in pos.pieces() {
        counts[p.color.index()][p.kind.index()] += 1;
    }

    // Любая пешка, конь, ладья или ферзь — материала достаточно.
    for count in counts.iter() {
        if count[0] > 0 || count[1] > 0 || count[3] > 0 || count[4] > 0 {
            return false;
        }
    }

    let bishops_total = counts[0][2] + counts[1][2];
    if bishops_total == 0 {
        return true; // K-K
    }
    if bishops_total == 1 {
        return true; // K+слон против K
    }
    if bishops_total == 2 && counts[0][2] == 1 && counts[1][2] == 1 {
        // K+B против K+B: мат возможен, только если слоны на разных цветах полей.
        let mut light = 0usize;
        let mut dark = 0usize;
        for (sq, p) in pos.pieces() {
            if p.kind == PieceKind::Bishop {
                if (file_of(sq) + rank_of(sq)).is_multiple_of(2) {
                    dark += 1;
                } else {
                    light += 1;
                }
            }
        }
        return light == 2 || dark == 2; // оба слона на одном цвете — мат невозможен
    }
    false
}
