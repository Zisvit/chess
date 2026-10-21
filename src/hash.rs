//! Zobrist-хеширование позиции (для транспозиционной таблицы и повторов).

use std::sync::OnceLock;

use crate::board::{file_of, Color, Position};

struct Tables {
    piece: [[u64; 12]; 64],
    castling: [u64; 16],
    ep_file: [u64; 8],
    side: u64,
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut seed: u64 = 0x0123_4567_89AB_CDEF;
        let mut piece = [[0u64; 12]; 64];
        for sq in piece.iter_mut() {
            for key in sq.iter_mut() {
                *key = splitmix64(&mut seed);
            }
        }
        let mut castling = [0u64; 16];
        for key in castling.iter_mut() {
            *key = splitmix64(&mut seed);
        }
        let mut ep_file = [0u64; 8];
        for key in ep_file.iter_mut() {
            *key = splitmix64(&mut seed);
        }
        let side = splitmix64(&mut seed);
        Tables {
            piece,
            castling,
            ep_file,
            side,
        }
    })
}

/// 64-битный ключ позиции.
pub fn hash_position(pos: &Position) -> u64 {
    let t = tables();
    let mut h = 0u64;
    for rank in 0..8 {
        for file in 0..8 {
            let sq = crate::board::make_sq(file, rank);
            if let Some(p) = pos.squares[sq as usize] {
                h ^= t.piece[rank * 8 + file][p.kind.index() + p.color.index() * 6];
            }
        }
    }
    h ^= t.castling[(pos.castling & 0x0f) as usize];
    if let Some(ep) = pos.ep {
        h ^= t.ep_file[file_of(ep)];
    }
    if pos.turn == Color::White {
        h ^= t.side;
    }
    h
}
