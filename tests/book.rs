//! Тесты IF/ELSE-книги из `chess-counter-scheme.md`.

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
fn часть_a2_все_ветки_легальны_в_партии() {
    // Глубина 2 части A: линия e4 → X → наш → Y → наш-3-й.
    // SAN из книги должен парситься и быть легальным на каждом шаге.
    let lines: &[(&str, &[&str])] = &[
        (
            "e5",
            &[
                "Nc6", "Nf6", "d6", "Bc5", "Be7", "f6", "f5", "d5", "g6", "h6", "b6", "Qe7", "c6",
                "a6", "Bd6",
            ],
        ),
        (
            "c5",
            &[
                "d6", "Nc6", "e6", "a6", "Nf6", "g6", "e5", "b6", "Qb6", "f6", "Qc7", "Qa5",
            ],
        ),
        ("d5", &["Qxd5", "Nf6", "c6", "g6", "Qd6"]),
    ];
    for (black_first, seconds) in lines {
        let ours2 = white_after_e4(black_first)
            .unwrap_or_else(|| panic!("нет ответа на {black_first}"))
            .san
            .to_string();
        for black_second in *seconds {
            // Собираем историю из SAN по живой позиции.
            let mut pos = Position::start();
            let mut sans: Vec<String> = Vec::new();
            for san in ["e4", black_first, ours2.as_str(), black_second] {
                let mv = parse_move(&pos, san)
                    .unwrap_or_else(|e| panic!("ход {san} не парсится в {:?}: {e}", pos));
                pos = chess::moves::make_move(&pos, &mv);
                sans.push(san.to_string());
            }
            let bm = book_move(&sans, &pos, Color::White)
                .unwrap_or_else(|| panic!("нет ветки книги на {black_first} {black_second}"));
            assert!(
                parse_move(&pos, bm.san).is_ok(),
                "ответ {} {} -> {} нелегален: {}",
                black_first,
                black_second,
                bm.san,
                bm.reason
            );
        }
    }
}

#[test]
fn часть_b2_все_ветки_легальны_в_партии() {
    // Глубина 2 части B: линия W1 → наш → W2 → наш-2-й.
    let lines: &[(&str, &str, &[&str], &str)] = &[
        (
            "e4",
            "e5",
            &[
                "Nf3", "Bc4", "Nc3", "Bb5", "f4", "d4", "Qh5", "d3", "g4", "a4",
            ],
            "e4",
        ),
        (
            "d4",
            "Nf6",
            &["c4", "Nf3", "e3", "g3", "Bf4", "Nc3", "f3"],
            "d4",
        ),
        ("c4", "Nf6", &["Nc3", "Nf3", "g3", "d4", "e3"], "c4"),
        ("Nf3", "d5", &["c4", "g3", "d4", "e3"], "Nf3"),
    ];
    for (w1, ours1, seconds, _tag) in lines {
        for w2 in *seconds {
            let mut pos = Position::start();
            let mut sans: Vec<String> = Vec::new();
            for san in [*w1, *ours1, *w2] {
                let mv = parse_move(&pos, san)
                    .unwrap_or_else(|e| panic!("ход {san} не парсится в {:?}: {e}", pos));
                pos = chess::moves::make_move(&pos, &mv);
                sans.push(san.to_string());
            }
            let bm = book_move(&sans, &pos, Color::Black)
                .unwrap_or_else(|| panic!("нет ветки книги на {w1} {w2}"));
            assert!(
                parse_move(&pos, bm.san).is_ok(),
                "ответ ({w1} {w2}) -> {} нелегален: {}",
                bm.san,
                bm.reason
            );
        }
    }
}

#[test]
fn часть_a_все_ветки_легальны_в_партии() {
    // Каждая из 20 веток части A: e4 → ход чёрных → SAN из книги должен
    // парситься и быть легальным. Ловит опечатки в таблице San.
    let branches = [
        "e5", "c5", "e6", "c6", "d5", "d6", "g6", "Nf6", "Nc6", "Na6", "Nh6", "a6", "a5", "b6",
        "b5", "f6", "f5", "g5", "h6", "h5",
    ];
    assert_eq!(
        branches.len(),
        20,
        "в схеме ровно 20 ходов чёрных после 1.e4"
    );
    for black_move in branches {
        let mut pos = Position::start();
        let mv = parse_move(&pos, "e4").unwrap_or_else(|e| panic!("e4 не парсится: {e}"));
        pos = chess::moves::make_move(&pos, &mv);
        let opp = parse_move(&pos, black_move)
            .unwrap_or_else(|e| panic!("{black_move} не парсится: {e}"));
        pos = chess::moves::make_move(&pos, &opp);
        let sans = vec!["e4".to_string(), black_move.to_string()];
        let bm = book_move(&sans, &pos, Color::White)
            .unwrap_or_else(|| panic!("нет ветки книги на {black_move}"));
        assert!(
            parse_move(&pos, bm.san).is_ok(),
            "ответ {black_move} -> {} нелегален: {}",
            bm.san,
            bm.reason
        );
    }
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
    // Глубина 2: чёрные на ходе 3(e4 e5 Nf3) теперь отвечают из книги,
    // поэтому «молчит» берём глубже — 5 ходов.
    let sans = vec![
        "e4".to_string(),
        "e5".to_string(),
        "Nf3".to_string(),
        "Nc6".to_string(),
        "Bb5".to_string(),
    ];
    assert!(book_move(&sans, &pos, Color::White).is_none());
    assert!(book_move(&sans, &pos, Color::Black).is_none());
}
