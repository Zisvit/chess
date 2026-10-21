//! Отладочный пример: perft с разбивкой по корням.

use chess::board::Position;
use chess::moves::{make_move, perft_divide};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let fen = &args[0];
    let depth: u32 = args[1].parse().unwrap();
    let pos = Position::from_fen(fen).unwrap();
    for (mv, n) in perft_divide(&pos, depth) {
        println!("{}\t{}\t{}", mv.uci(), n, make_move(&pos, &mv).to_fen());
    }
}
