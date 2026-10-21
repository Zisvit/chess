//! Тесты оценки и поиска.

use chess::board::Position;
use chess::engine::{Limits, Searcher, MATE};
use chess::eval::evaluate_white;
use chess::moves::make_move;
use chess::san::parse_move;

#[test]
fn симметричная_позиция_оценивается_в_ноль() {
    let pos = Position::start();
    assert_eq!(evaluate_white(&pos), 0, "стартовая позиция симметрична");
}

#[test]
fn ферзь_ценнее_ладьи() {
    let pos = Position::from_fen("4k3/8/8/8/8/8/8/3QK3 w - - 0 1").unwrap();
    assert!(
        evaluate_white(&pos) > 800,
        "ферзь должен стоить больше ладьи"
    );
}

#[test]
fn мат_в_один_находится() {
    // Ra8# — чёрный король на h8, белый король на g6 прикрывает g7/h7.
    let pos = Position::from_fen("7k/8/6K1/8/8/8/8/R7 w - - 0 1").unwrap();
    let mut searcher = Searcher::new();
    let res = searcher.search(&pos, Limits::new(3, 2_000));
    let mv = res.best.expect("ход должен найтись");
    assert_eq!(mv.uci(), "a1a8", "единственный ход — Ra8#");
    assert!(
        res.score >= MATE - 100,
        "оценка должна быть матной: {}",
        res.score
    );
}

#[test]
fn мат_противника_обнаруживается() {
    // Ф Fool's mate: после 1.f3 e5 2.g4 чёрные матят.
    let mut pos = Position::start();
    for san in ["f3", "e5", "g4"] {
        let mv = parse_move(&pos, san).unwrap();
        pos = make_move(&pos, &mv);
    }
    let mut searcher = Searcher::new();
    let res = searcher.search(&pos, Limits::new(3, 2_000));
    let mv = res.best.expect("ход должен найтись");
    assert_eq!(mv.uci(), "d8h4", "чёрные должны найти Qh4#");
    assert!(res.score >= MATE - 100);
}

#[test]
fn не_берёт_под_защитой() {
    // Конь c3 может взять пешку d5, но её прикрывает пешка e6 — конь отдаётся за пешку.
    let pos = Position::from_fen("4k3/8/4p3/3p4/8/2N5/8/4K3 w - - 0 1").unwrap();
    let mut searcher = Searcher::new();
    let res = searcher.search(&pos, Limits::new(4, 3_000));
    let mv = res.best.expect("ход должен найтись");
    assert!(
        !mv.uci().starts_with("c3d5"),
        "нельзя отдавать коня под защиту пешки: {}",
        mv.uci()
    );
}

#[test]
fn поиск_укладывается_в_лимит_времени() {
    let pos = Position::start();
    let mut searcher = Searcher::new();
    let started = std::time::Instant::now();
    let res = searcher.search(&pos, Limits::new(64, 500));
    let elapsed = started.elapsed().as_millis();
    assert!(
        elapsed < 3_000,
        "поиск занял {elapsed} мс при лимите 500 мс"
    );
    assert!(res.best.is_some(), "ход должен найтись");
}

#[test]
fn уровень_1_быстрый_и_осмысленный() {
    let pos = Position::start();
    let mut searcher = Searcher::new();
    let res = searcher.search(&pos, Limits::new(1, 1_500));
    let mv = res.best.expect("ход должен найтись");
    // Первым ходом развивают фигуру, а не шершат короля/ладью/ферзя.
    let piece = pos.squares[mv.from as usize].expect("на from должна быть фигура");
    use chess::board::PieceKind::{Bishop, Knight, Pawn};
    assert!(
        matches!(piece.kind, Pawn | Knight | Bishop),
        "неожиданный первый ход: {} ({:?})",
        mv.uci(),
        piece.kind
    );
}
