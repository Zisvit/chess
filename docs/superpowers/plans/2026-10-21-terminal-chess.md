# Терминальные шахматы — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Рабочие шахматы в терминале на Rust (0 зависимостей) с ИИ по IF/ELSE-схеме из `chess-counter-scheme.md`.

**Architecture:** Крейс-библиотека `chess` (`src/lib.rs`) + бинарник (`src/main.rs`). Доска 0x88,
генерация легальных ходов через псевдолегальные + фильтр «свой король под шахом»,
оценка материал+PST, поиск альфа-бета с quiescence и TT. UI — REPL с ANSI-доской.

**Tech Stack:** Rust 1.96 (edition 2021), только `std`, `cargo test`, `cargo clippy`, `cargo fmt`.

---

### Task 1: Каркас крейса и доска

**Files:**
- Create: `Cargo.toml`, `src/lib.rs`, `src/board.rs`

- [ ] **Step 1:** `Cargo.toml` с `[lib] name = "chess"` и `[[bin]] name = "chess"`, edition 2021.
- [ ] **Step 2:** `src/board.rs`: `Color`, `PieceKind`, `Piece`, `Position { squares: [Option<Piece>; 128], turn, castling, ep, halfmove, fullmove }`,
  хелперы `make_sq/file_of/rank_of/on_board/sq_name`, константы рокировки, `from_fen`/`to_fen`.
- [ ] **Step 3:** `src/lib.rs` с `pub mod board;`.
- [ ] **Step 4:** `cargo build` → зелёный.
- [ ] **Step 5:** commit.

### Task 2: Атаки, шах/мат/пат, генерация ходов, perft

**Files:**
- Create: `src/rules.rs`, `src/moves.rs`, `src/hash.rs`

- [ ] **Step 1:** `rules.rs`: `is_square_attacked` (пешки/конь/король/скользящие), `king_square`, `in_check`.
- [ ] **Step 2:** `moves.rs`: `Move { from, to, promo }`, `generate_pseudo_legal`, `generate_legal`,
  `make_move` (рокировка, ep, превращение, права, часы), `perft`.
- [ ] **Step 3:** `hash.rs`: Zobrist (splitmix64, `OnceLock`).
- [ ] **Step 4:** `tests/perft.rs`: 6 эталонных позиций с известными числами узлов.
- [ ] **Step 5:** `cargo test` → все perft зелёные (иначе баг в правилах).
- [ ] **Step 6:** commit.

### Task 3: SAN и разбор ввода

**Files:**
- Create: `src/san.rs`, `tests/san.rs`

- [ ] **Step 1:** `move_to_san` (дисambiguация, `x`, `=Q`, `+`/`#`, `O-O`).
- [ ] **Step 2:** `parse_move`: матчинг по кандидатам (SAN, SAN без `x`, SAN без `=`, UCI).
- [ ] **Step 3:** `tests/san.rs`: рэнд-партию (seed) — все ходы SAN→UCI→SAN совпадают.
- [ ] **Step 4:** `cargo test` → зелёный.
- [ ] **Step 5:** commit.

### Task 4: Оценка и поиск

**Files:**
- Create: `src/eval.rs`, `src/engine.rs`, `tests/engine.rs`

- [ ] **Step 1:** `eval.rs`: материал + PST (пешка/конь/слон/ладья/ферзь/король) + пешечная структура
  (сдвоенные, изолированные, проходные) + подвижность + темп.
- [ ] **Step 2:** `engine.rs`: `alpha_beta`, `quiescence`, TT (HashMap<u64, TTEntry>), killer/history,
  MVV-LVA, итеративное углубление, лимит времени.
- [ ] **Step 3:** `tests/engine.rs`: мат в 1 находится; ферзь не отдаётся даром за ладью; время ≤ лимита.
- [ ] **Step 4:** `cargo test` → зелёный.
- [ ] **Step 5:** commit.

### Task 5: IF/ELSE-книга

**Files:**
- Create: `src/book.rs`, `tests/book.rs`

- [ ] **Step 1:** Part A: 20 веток (ход чёрных после 1.e4 → наш ответ) + ELSE-fallback.
- [ ] **Step 2:** Part B: любой первый ход белых → ответ чёрных + ELSE-fallback `d5`.
- [ ] **Step 3:** `book_move(history, pos, ai_color)` + проверка легальности ответа.
- [ ] **Step 4:** `tests/book.rs`: по одному тесту на каждую ветку Part A/B.
- [ ] **Step 5:** commit.

### Task 6: PGN и рендер

**Files:**
- Create: `src/pgn.rs`, `src/render.rs`, `tests/pgn.rs`

- [ ] **Step 1:** `pgn.rs`: `to_pgn` (заголовки + SAN-список), `from_pgn` (комментарии/варианции отбрасываются).
- [ ] **Step 2:** `render.rs`: ANSI 24-бит, юникод/ASCII, подсветки (ход/шах/цели), координаты, флип.
- [ ] **Step 3:** `tests/pgn.rs`: экспорт→импорт→экспорт даёт тот же текст.
- [ ] **Step 4:** commit.

### Task 7: UI и CLI

**Files:**
- Create: `src/ui.rs`, `src/main.rs`

- [ ] **Step 1:** `ui.rs`: `Game` (история позиций, undo), меню режимов, REPL-цикл, команды, статус-панель.
- [ ] **Step 2:** `main.rs`: CLI `--mode --level --color --fen --no-color --ascii --legal-moves --perft`.
- [ ] **Step 3:** `cargo run -- --legal-moves` печатает 20 ходов стартовой позиции.
- [ ] **Step 4:** commit.

### Task 8: Внешняя сверка с chess-MCP и финальная проверка

**Files:**
- Modify: `README.md` (создать)

- [ ] **Step 1:** Для 12 позиций (start, Kiwipete, ep, рокировка через шах, превращение, пин) получить
  список легальных ходов из `chess --fen ... --legal-moves` и из `chess.create_game` + `chess.game_legal_moves`.
- [ ] **Step 2:** Сравнить отсортированные списки UCI; расхождения → правка + повтор.
- [ ] **Step 3:** `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt`.
- [ ] **Step 4:** README: запуск, команды, режимы, архитектура.
- [ ] **Step 5:** commit.

---

**Self-review:** покрытие спеки — правила (Task 2), SAN (3), оценка/поиск (4), книга (5), PGN (6),
интерфейс/режимы (7), проверка (8). Placeholder'ов нет; все сигнатуры заданы в задачах 1–7.
