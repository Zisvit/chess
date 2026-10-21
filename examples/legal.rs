//! Отладочный пример: печатает легальные ходы для FEN из аргументов.

use chess::board::Position;
use chess::moves::generate_legal;

fn main() {
    for fen in std::env::args().skip(1) {
        let pos = match Position::from_fen(&fen) {
            Ok(p) => p,
            Err(e) => {
                println!("ERR {fen}: {e}");
                continue;
            }
        };
        let mut v: Vec<String> = generate_legal(&pos).iter().map(|m| m.uci()).collect();
        v.sort();
        println!("{fen}\t{}", v.join(" "));
    }
}
