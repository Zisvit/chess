//! Генерация ходов, применение хода, perft.

use crate::board::{
    file_of, make_sq, on_board, rank_of, sq_name, Color, Piece, PieceKind, Position, Sq, CASTLE_BK,
    CASTLE_BQ, CASTLE_WK, CASTLE_WQ,
};
use crate::rules::{
    in_check, is_square_attacked, BISHOP_OFFSETS, KING_OFFSETS, KNIGHT_OFFSETS, QUEEN_OFFSETS,
    ROOK_OFFSETS,
};

/// Ход: откуда, куда и (опционально) в какую фигуру превращается пешка.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Move {
    pub from: Sq,
    pub to: Sq,
    pub promo: Option<PieceKind>,
}

impl Move {
    pub fn new(from: Sq, to: Sq) -> Move {
        Move {
            from,
            to,
            promo: None,
        }
    }

    pub fn promotion(from: Sq, to: Sq, kind: PieceKind) -> Move {
        Move {
            from,
            to,
            promo: Some(kind),
        }
    }

    /// Ход в нотации UCI: «e2e4», «e7e8q».
    pub fn uci(&self) -> String {
        let mut s = format!("{}{}", sq_name(self.from), sq_name(self.to));
        if let Some(p) = self.promo {
            s.push(p.char());
        }
        s
    }

    /// Рокировка?
    pub fn is_castle(&self) -> bool {
        file_of(self.from) == 4
            && file_of(self.to) != 4
            && (self.to as i32 - self.from as i32).abs() == 2
    }

    /// Двойной ход пешки? (в 0x88 один ранг = 16, два ранга = 32)
    pub fn is_double_push(&self) -> bool {
        (self.to as i32 - self.from as i32).abs() == 32
    }
}

/// Взятие? (включая en passant)
pub fn is_capture(pos: &Position, mv: &Move) -> bool {
    if pos.squares[mv.to as usize].is_some() {
        return true;
    }
    if let Some(ep) = pos.ep {
        if mv.to == ep {
            if let Some(p) = pos.squares[mv.from as usize] {
                if p.kind == PieceKind::Pawn && file_of(mv.from) != file_of(mv.to) {
                    return true;
                }
            }
        }
    }
    false
}

/// Псевдолегальные ходы (без проверки шаха своему королю).
pub fn generate_pseudo_legal(pos: &Position) -> Vec<Move> {
    let mut moves = Vec::with_capacity(40);
    let us = pos.turn;
    for rank in 0..8 {
        for file in 0..8 {
            let from = make_sq(file, rank);
            let piece = match pos.squares[from as usize] {
                Some(p) if p.color == us => p,
                _ => continue,
            };
            match piece.kind {
                PieceKind::Pawn => gen_pawn(pos, from, us, &mut moves),
                PieceKind::Knight => gen_step(pos, from, &KNIGHT_OFFSETS, &mut moves),
                PieceKind::Bishop => gen_slide(pos, from, &BISHOP_OFFSETS, &mut moves),
                PieceKind::Rook => gen_slide(pos, from, &ROOK_OFFSETS, &mut moves),
                PieceKind::Queen => gen_slide(pos, from, &QUEEN_OFFSETS, &mut moves),
                PieceKind::King => {
                    gen_step(pos, from, &KING_OFFSETS, &mut moves);
                    gen_castle(pos, from, &mut moves);
                }
            }
        }
    }
    moves
}

/// Легальные ходы: псевдолегальные, из которых убираем те, что оставляют своего короля под шахом.
pub fn generate_legal(pos: &Position) -> Vec<Move> {
    let mut out = Vec::with_capacity(40);
    for mv in generate_pseudo_legal(pos) {
        let np = make_move(pos, &mv);
        if !in_check(&np, pos.turn) {
            out.push(mv);
        }
    }
    out
}

/// Все легальные ходы в UCI (для отладки и сверки).
pub fn legal_moves_uci(pos: &Position) -> Vec<String> {
    generate_legal(pos).iter().map(|m| m.uci()).collect()
}

fn gen_step(pos: &Position, from: Sq, offsets: &[i32], moves: &mut Vec<Move>) {
    let us = pos.turn;
    for &d in offsets {
        let t = from as i32 + d;
        if !on_board(t) {
            continue;
        }
        match pos.squares[t as usize] {
            Some(p) if p.color != us => moves.push(Move::new(from, t as Sq)),
            None => moves.push(Move::new(from, t as Sq)),
            _ => {}
        }
    }
}

fn gen_slide(pos: &Position, from: Sq, offsets: &[i32], moves: &mut Vec<Move>) {
    let us = pos.turn;
    for &d in offsets {
        let mut t = from as i32 + d;
        while on_board(t) {
            match pos.squares[t as usize] {
                Some(p) if p.color == us => break,
                Some(_) => {
                    moves.push(Move::new(from, t as Sq));
                    break;
                }
                None => moves.push(Move::new(from, t as Sq)),
            }
            t += d;
        }
    }
}

fn gen_pawn(pos: &Position, from: Sq, us: Color, moves: &mut Vec<Move>) {
    let dir: i32 = if us == Color::White { 16 } else { -16 };
    let start_rank = if us == Color::White { 1 } else { 6 };
    let last_rank = if us == Color::White { 7 } else { 0 };

    // Вперёд.
    let one = from as i32 + dir;
    if on_board(one) && pos.squares[one as usize].is_none() {
        if rank_of(one as Sq) == last_rank {
            for kind in PieceKind::promotions() {
                moves.push(Move::promotion(from, one as Sq, kind));
            }
        } else {
            moves.push(Move::new(from, one as Sq));
            let two = one + dir;
            if rank_of(from) == start_rank && on_board(two) && pos.squares[two as usize].is_none() {
                moves.push(Move::new(from, two as Sq));
            }
        }
    }

    // Взятия (включая en passant).
    for df in [-1i32, 1] {
        let t = from as i32 + dir + df;
        if !on_board(t) {
            continue;
        }
        let target = t as Sq;
        match pos.squares[target as usize] {
            Some(p) if p.color != us => {
                if rank_of(target) == last_rank {
                    for kind in PieceKind::promotions() {
                        moves.push(Move::promotion(from, target, kind));
                    }
                } else {
                    moves.push(Move::new(from, target));
                }
            }
            None => {
                if pos.ep == Some(target) {
                    moves.push(Move::new(from, target));
                }
            }
            _ => {}
        }
    }
}

fn gen_castle(pos: &Position, from: Sq, moves: &mut Vec<Move>) {
    let us = pos.turn;
    let them = us.opposite();
    let base = if us == Color::White { 0 } else { 112 };
    let king = base + 4;
    if from != king {
        return;
    }
    let rook_ok = |sq: Sq, color: Color| -> bool {
        matches!(pos.squares[sq as usize], Some(Piece { kind: PieceKind::Rook, color: c }) if c == color)
    };

    // Короткая: e1 -> g1, ладья h1 -> f1.
    // От короля (e1=4): f1=+1, g1=+2, h1=+3.
    let short_right = if us == Color::White {
        CASTLE_WK
    } else {
        CASTLE_BK
    };
    if pos.castling & short_right != 0
        && pos.squares[(king + 1) as usize].is_none()
        && pos.squares[(king + 2) as usize].is_none()
        && rook_ok(king + 3, us)
        && !is_square_attacked(pos, king, them)
        && !is_square_attacked(pos, king + 1, them)
        && !is_square_attacked(pos, king + 2, them)
    {
        moves.push(Move::new(king, king + 2));
    }

    // Длинная: e1 -> c1, ладья a1 -> d1.
    // От короля (e1=4): d1=-1, c1=-2, b1=-3, a1=-4.
    let long_right = if us == Color::White {
        CASTLE_WQ
    } else {
        CASTLE_BQ
    };
    if pos.castling & long_right != 0
        && pos.squares[(king - 3) as usize].is_none()
        && pos.squares[(king - 2) as usize].is_none()
        && pos.squares[(king - 1) as usize].is_none()
        && rook_ok(king - 4, us)
        && !is_square_attacked(pos, king, them)
        && !is_square_attacked(pos, king - 1, them)
        && !is_square_attacked(pos, king - 2, them)
    {
        moves.push(Move::new(king, king - 2));
    }
}

/// Применить ход: возвращает новую позицию.
pub fn make_move(pos: &Position, mv: &Move) -> Position {
    let mut np = pos.clone();
    let piece = match pos.squares[mv.from as usize] {
        Some(p) => p,
        None => return np,
    };

    let mut captured: Option<Sq> = None;
    if pos.squares[mv.to as usize].is_some() {
        captured = Some(mv.to);
    }

    // En passant: пешка берёт пешку в обход.
    if piece.kind == PieceKind::Pawn {
        if let Some(ep) = pos.ep {
            if mv.to == ep && captured.is_none() && file_of(mv.from) != file_of(mv.to) {
                let cap = if piece.color == Color::White {
                    mv.to - 16
                } else {
                    mv.to + 16
                };
                np.squares[cap as usize] = None;
                captured = Some(cap);
            }
        }
    }

    np.squares[mv.from as usize] = None;
    np.squares[mv.to as usize] = Some(piece);

    // Рокировка: перенос ладьи.
    if piece.kind == PieceKind::King && mv.is_castle() {
        let base = if piece.color == Color::White { 0 } else { 112 };
        let (rook_from, rook_to) = if file_of(mv.to) == 6 {
            (base + 7, base + 5)
        } else {
            (base, base + 3)
        };
        np.squares[rook_to as usize] = np.squares[rook_from as usize];
        np.squares[rook_from as usize] = None;
    }

    // Превращение.
    if piece.kind == PieceKind::Pawn {
        let last_rank = if piece.color == Color::White { 7 } else { 0 };
        if rank_of(mv.to) == last_rank {
            let kind = mv.promo.unwrap_or(PieceKind::Queen);
            np.squares[mv.to as usize] = Some(Piece {
                kind,
                color: piece.color,
            });
        }
    }

    // Права рокировки.
    let mut rights = np.castling;
    if piece.kind == PieceKind::King {
        if piece.color == Color::White {
            rights &= !(CASTLE_WK | CASTLE_WQ);
        } else {
            rights &= !(CASTLE_BK | CASTLE_BQ);
        }
    }
    for sq in [Some(mv.from), captured].into_iter().flatten() {
        match sq {
            0 => rights &= !CASTLE_WQ,
            7 => rights &= !CASTLE_WK,
            112 => rights &= !CASTLE_BQ,
            119 => rights &= !CASTLE_BK,
            _ => {}
        }
    }
    np.castling = rights;

    // En passant: поле появляется только после двойного хода пешки.
    np.ep = None;
    if piece.kind == PieceKind::Pawn && mv.is_double_push() {
        np.ep = Some(((mv.from as i32 + mv.to as i32) / 2) as Sq);
    }

    // Счётчики.
    if piece.kind == PieceKind::Pawn || captured.is_some() {
        np.halfmove = 0;
    } else {
        np.halfmove = pos.halfmove + 1;
    }
    if pos.turn == Color::Black {
        np.fullmove = pos.fullmove + 1;
    }
    np.turn = pos.turn.opposite();
    np
}

/// Число листьев дерева на глубине `depth` (для проверки правил).
pub fn perft(pos: &Position, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }
    let mut nodes = 0;
    for mv in generate_legal(pos) {
        nodes += perft(&make_move(pos, &mv), depth - 1);
    }
    nodes
}

/// Perft с разбивкой по корням (для отладки).
pub fn perft_divide(pos: &Position, depth: u32) -> Vec<(Move, u64)> {
    let mut out = Vec::new();
    for mv in generate_legal(pos) {
        let n = perft(&make_move(pos, &mv), depth - 1);
        out.push((mv, n));
    }
    out
}
