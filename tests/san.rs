//! Тесты нотации: генерация SAN, разбор ввода, round-trip FEN.

use chess::board::Position;
use chess::moves::{generate_legal, make_move};
use chess::san::{move_to_san, parse_move};

/// Простой детерминированный ГПСЧ (xorshift64).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

#[test]
fn fen_round_trip() {
    let fens = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
        "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    ];
    for fen in fens {
        let pos = Position::from_fen(fen).expect("корректный FEN");
        assert_eq!(pos.to_fen(), fen, "FEN не совпал: {fen}");
    }
}

#[test]
fn разбор_ввода() {
    let pos = Position::start();
    let mv = parse_move(&pos, "e4").expect("e4 допустим");
    assert_eq!(mv.uci(), "e2e4");

    let mv = parse_move(&pos, "e2e4").expect("UCI допустим");
    assert_eq!(mv.uci(), "e2e4");

    let mv = parse_move(&pos, "Nf3").expect("Nf3 допустим");
    assert_eq!(mv.uci(), "g1f3");

    assert!(parse_move(&pos, "e5").is_err());
    assert!(parse_move(&pos, "wtf").is_err());
}

#[test]
fn рокировка_и_превращение() {
    // Рокировка белыми: O-O.
    let pos = Position::from_fen("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1").unwrap();
    let mv = parse_move(&pos, "O-O").expect("O-O допустим");
    assert_eq!(mv.uci(), "e1g1");
    let mv = parse_move(&pos, "0-0").expect("0-0 тоже допустим");
    assert_eq!(mv.uci(), "e1g1");
    let mv = parse_move(&pos, "O-O-O").expect("O-O-O допустим");
    assert_eq!(mv.uci(), "e1c1");

    // Превращение.
    let pos = Position::from_fen("8/P7/8/8/8/8/8/K6k w - - 0 1").unwrap();
    let mv = parse_move(&pos, "a8=Q").expect("превращение допустимо");
    assert_eq!(mv.uci(), "a7a8q");
    let mv = parse_move(&pos, "a8=N").expect("превращение в коня допустимо");
    assert_eq!(mv.uci(), "a7a8n");
}

#[test]
fn пешечный_захват_в_сан_начинается_с_файла() {
    let pos =
        Position::from_fen("rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2").unwrap();
    let mv = parse_move(&pos, "exd5").expect("exd5 допустим");
    assert_eq!(move_to_san(&pos, &mv), "exd5");
}

#[test]
fn шах_и_мат_в_нотации() {
    // Ф Fool's mate: Qh4#.
    let mut pos = Position::start();
    for san in ["f3", "e5", "g4"] {
        let mv = parse_move(&pos, san).expect("ход допустим");
        pos = make_move(&pos, &mv);
    }
    let mv = parse_move(&pos, "Qh4").expect("Qh4 допустим");
    assert_eq!(move_to_san(&pos, &mv), "Qh4#");

    // Ввод со знаком шаха тоже понимается.
    let mv2 = parse_move(&pos, "Qh4+").expect("Qh4+ допустим");
    assert_eq!(mv2, mv);
}

#[test]
fn san_round_trip_на_случайной_партии() {
    let mut rng = Rng(0x2545_F491_4F6C_DD1D);
    let mut pos = Position::start();
    for _ in 0..120 {
        let moves = generate_legal(&pos);
        if moves.is_empty() {
            break;
        }
        let mv = moves[(rng.next() % moves.len() as u64) as usize];
        let san = move_to_san(&pos, &mv);
        let parsed = parse_move(&pos, &san).expect("SAN должен разбираться обратно");
        assert_eq!(parsed, mv, "SAN {san} не совпал с ходом {}", mv.uci());
        pos = make_move(&pos, &mv);
    }
}

#[test]
fn disambiguация_при_двух_конях() {
    // Два коня на b1 и f3 могут пойти на d2 — нужен файл.
    let pos = Position::from_fen("4k3/8/8/8/8/5N2/8/1N2K3 w - - 0 1").unwrap();
    let mv = parse_move(&pos, "Nbd2").expect("Nbd2 допустим");
    assert_eq!(mv.uci(), "b1d2");
    let mv = parse_move(&pos, "Nfd2").expect("Nfd2 допустим");
    assert_eq!(mv.uci(), "f3d2");
}
