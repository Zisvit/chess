//! Тесты IF/ELOSE-книги из `chess-counter-scheme.md`.

use chess::board::{Color, Position};
use chess::book::{black_vs_any, book_move, white_after_e4};
use chess::san::parse_move;

#[test]
fn часть_a_все_20_ответов() {
    let cases = [
        ("e5", "Nf3"),
        ("c5", "Nf3"),
        ("e6", "d4"),
        ("c6", "d4"),
        ("d5", "exd5"),
        ("d6", "d4"),
        ("g6", "d4"),
        ("Nf6", "e5"),
        ("Nc6", "d4"),
        ("Na6", "d4"),
        ("Nh6", "d4"),
        ("a6", "d4"),
        ("a5", "d4"),
        ("b6", "d4"),
        ("b5", "Bxb5"),
        ("f6", "d4"),
        ("f5", "exf5"),
        ("g5", "d4"),
        ("h6", "d4"),
        ("h5", "d4"),
    ];
    assert_eq!(cases.len(), 20, "в схеме ровно 20 веток");
    for (black_move, our_move) in cases {
        let bm = white_after_e4(black_move).unwrap_or_else(|| panic!("нет ответа на {black_move}"));
        assert_eq!(bm.san, our_move, "ответ на {black_move}");
        assert!(!bm.reason.is_empty(), "у ответа должно быть объяснение");
    }
}

#[test]
fn часть_a_неизвестный_ход_возвращает_none() {
    assert!(white_after_e4("Qh4").is_none());
}

#[test]
fn часть_b_ответы_на_любой_первый_ход() {
    let cases = [
        ("e4", "e5"),
        ("d4", "Nf6"),
        ("c4", "Nf6"),
        ("Nf3", "d5"),
        ("Nc3", "d5"),
        ("b4", "d5"),
        ("a3", "d5"),
        ("Na3", "d5"),
    ];
    for (white_move, our_move) in cases {
        let bm = black_vs_any(white_move).expect("ответ должен быть");
        assert_eq!(bm.san, our_move, "ответ на {white_move}");
    }
}

#[test]
fn часть_b_else_страховка() {
    // Хода нет в таблице — срабатывает ELSE-ветка.
    let bm = black_vs_any("Ra3").expect("ELSE-ответ должен быть");
    assert_eq!(bm.san, "d5");
    assert!(bm.reason.contains("ELSE"));
}

#[test]
fn книга_начинает_с_e4_за_белых() {
    let pos = Position::start();
    let bm = book_move(&[], &pos, Color::White).expect("первый ход белых из книги");
    assert_eq!(bm.san, "e4");
}

#[test]
fn книга_отвечает_на_ход_противника() {
    // Белые сыграли e4, чёрные ответили c5 → по схеме Nf3.
    let mut pos = Position::start();
    let mv = parse_move(&pos, "e4").unwrap();
    pos = chess::moves::make_move(&pos, &mv);
    let mv = parse_move(&pos, "c5").unwrap();
    pos = chess::moves::make_move(&pos, &mv);

    let sans = vec!["e4".to_string(), "c5".to_string()];
    let bm = book_move(&sans, &pos, Color::White).expect("ответ из книги части A");
    assert_eq!(bm.san, "Nf3");
    // Ответ должен быть легальным в текущей позиции.
    assert!(parse_move(&pos, bm.san).is_ok());
}

#[test]
fn книга_чёрных_отвечает_на_первый_ход() {
    let mut pos = Position::start();
    let mv = parse_move(&pos, "e4").unwrap();
    pos = chess::moves::make_move(&pos, &mv);
    let sans = vec!["e4".to_string()];
    let bm = book_move(&sans, &pos, Color::Black).expect("ответ из книги части B");
    assert_eq!(bm.san, "e5");
    assert!(parse_move(&pos, bm.san).is_ok());
}

#[test]
fn после_дебюта_книга_молчит() {
    let pos = Position::start();
    let sans = vec!["e4".to_string(), "e5".to_string(), "Nf3".to_string()];
    assert!(book_move(&sans, &pos, Color::White).is_none());
    assert!(book_move(&sans, &pos, Color::Black).is_none());
}
