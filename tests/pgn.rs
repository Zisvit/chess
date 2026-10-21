//! Тесты экспорта и импорта PGN.

use chess::board::Position;
use chess::moves::make_move;
use chess::pgn::{from_pgn, to_pgn};
use chess::san::parse_move;

fn play(sans: &[&str]) -> (Position, Vec<chess::moves::Move>) {
    let mut pos = Position::start();
    let mut moves = Vec::new();
    for san in sans {
        let mv = parse_move(&pos, san).expect("ход допустим");
        moves.push(mv);
        pos = make_move(&pos, &mv);
    }
    (Position::start(), moves)
}

#[test]
fn экспорт_содержит_ходы_и_результат() {
    let (start, moves) = play(&["e4", "e5", "Nf3", "Nc6"]);
    let pgn = to_pgn(&start, &moves, "*");
    assert!(pgn.contains("[Event \"Terminal Chess\"]"), "нет заголовка");
    assert!(pgn.contains("1. e4 e5"), "нет первого хода: {pgn}");
    assert!(pgn.contains("2. Nf3 Nc6"), "нет второго хода: {pgn}");
    assert!(pgn.trim_end().ends_with('*'), "нет результата: {pgn}");
}

#[test]
fn импорт_экспорт_даёт_тот_же_текст() {
    let (start, moves) = play(&["e4", "e5", "Nf3", "Nc6", "Bb5", "a6", "Ba4", "Nf6"]);
    let pgn = to_pgn(&start, &moves, "*");
    let (start2, moves2) = from_pgn(&pgn).expect("PGN должен разбираться");
    assert_eq!(start2.to_fen(), start.to_fen());
    assert_eq!(moves2.len(), moves.len());
    let pgn2 = to_pgn(&start2, &moves2, "*");
    assert_eq!(pgn, pgn2, "PGN должен совпадать после round-trip");
}

#[test]
fn импорт_игнорирует_комментарии_и_вариации() {
    let pgn = "1. e4 {лучший ход} e5 (1... c5 {сицилианка} 2. Nf3) 2. Nf3 Nc6 *";
    let (_, moves) = from_pgn(pgn).expect("PGN должен разбираться");
    assert_eq!(moves.len(), 4, "ожидались 4 хода");
}

#[test]
fn импорт_учитывает_номера_ходов() {
    let pgn = "1.e4 e5 2.Nf3 Nc6 3.Bb5 a6 4.Ba4 Nf6 *";
    let (_, moves) = from_pgn(pgn).expect("PGN должен разбираться");
    assert_eq!(moves.len(), 8);
}
