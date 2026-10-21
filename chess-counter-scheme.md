# Шахматы: ВСЕ ходы противника + наш ELSE
> Схема-перебор как пишут программисты: `IF ход противника THEN наш ответ ELSE следующий вопрос`.
> Проверка движком: старт = 20 легальных ходов. Число Шеннона (всё дерево до мата) ~10^120 — его не перебираем, перебираем ГЕНЕРАТОР: на любой ход — свой `else`.

Файл: `chess-counter-scheme.md` | Позиция: старт `rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1`

---

## 0. Аксиома: почему именно 20?

```text
┌──────────────┐
│ START (белые)│
└──────┬───────┘
       v
◇ пешка a2-h2 свободна? ──YES──> ADD 1 шаг (8) + ADD 2 шага (8) = 16
◇ конь b1/g1 есть куда? ─YES──> Na3, Nc3, Nf3, Nh3 = 4
◇ слон/ладья/ферзь? ────NO────> 0 (заперты пешками)
ИТОГО: 16+4 = 20. Подтверждено вызовом chess_game_legal_moves.
То же зеркально за черных.
```

---

## 1. ЧАСТЬ А: Мы белые, играем 1.e4. Все 20 ответов черных + наш ELSE

Идея: мы фиксируем `1.e4`, тогда у противника РОВНО 20 веток. На каждую — свой `else`.

### 1.1 Таблица: ход черных -> наш ответ-заготовка

| # | IF черные играют | THEN мы (else-ответ) | Идея 1 фразой |
|---|------------------|----------------------|---------------|
| 1 | 1...e5 | 2.Nf3 | Испанка/итальянка, борьба за центр |
| 2 | 1...c5 | 2.Nf3 + 3.d4 | Сицилианка, вскрываем центр |
| 3 | 1...e6 | 2.d4 | Французская, занимаем центр пешками |
| 4 | 1...c6 | 2.d4 | Каро-Канн, то же |
| 5 | 1...d5 | 2.exd5 Qxd5 3.Nc3 | Скандинавка — отыгрываем темп нападением на ферзя |
| 6 | 1...d6 | 2.d4 Nf3 Nc3 | Пирц/Модерн, полный центр |
| 7 | 1...g6 | 2.d4 Bg5/Nc3 | Модерн, не даем fianchetto даром |
| 8 | 1...Nf6 | 2.e5 Nd5 3.d4 | Алехин — гоним коня пешками, центр нам |
| 9 | 1...Nc6 | 2.d4 / 2.Nf3 | Нимцович — занимаем центр |
| 10 | 1...Na6 | 2.d4 Nf3 Bxa6? | Крайний конь плох — наказываем центром |
| 11 | 1...Nh6 | 2.d4 Nf3 Bxh6? | То же, вскрываем h-вертикаль |
| 12 | 1...a6 | 2.d4 Nf3 Bd3 | Ждем, строим идеальный центр |
| 13 | 1...a5 | 2.d4 Nf3 Bb5+ | Используем слабость b5 |
| 14 | 1...b6 | 2.d4 Nc3 Nf3 Bd3 | Оуэн — занимаем центр, бьем по диагонали |
| 15 | 1...b5 | 2.Bxb5! | Просто забираем пешку |
| 16 | 1...f6 | 2.d4 Nc3 Bc4 | Ослабление короля — быстро развиваемся |
| 17 | 1...f5 | 2.exf5 Nf3 d4 | Забираем, король черных голый |
| 18 | 1...g5 | 2.d4 Qh5! Nf3 | Наказываем: угроза мата, слабость |
| 19 | 1...h6 | 2.d4 Nf3 Bc4 Nc3 | Ждем, центр наш |
| 20 | 1...h5 | 2.d4 Nf3 Bg5 | Фиксируем, давим |
| ELSE | невозможный ход | ERROR / claim draw | страховка программиста |

### 1.2 Блок-схема (цепочка ELSE — читать сверху вниз)

```text
START (после 1.e4, ход черных X)
  │
  ◇ X == e5? ──YES──> НАШ: Nf3 ──> END
  │ NO (else)
  ◇ X == c5? ──YES──> НАШ: Nf3 ──> END
  │ NO (else)
  ◇ X == e6? ──YES──> НАШ: d4 ──> END
  │ NO (else)
  ◇ X == c6? ──YES──> НАШ: d4 ──> END
  │ NO (else)
  ◇ X == d5? ──YES──> НАШ: exd5 ──> END
  │ NO (else)
  ◇ X == d6? ──YES──> НАШ: d4 ──> END
  │ NO (else)
  ◇ X == g6? ──YES──> НАШ: d4 ──> END
  │ NO (else)
  ◇ X == Nf6? ─YES──> НАШ: e5! ──> END
  │ NO (else)
  ◇ X == Nc6? ─YES──> НАШ: d4 ──> END
  │ NO (else)
  ◇ X == Na6/Nh6? ─YES> НАШ: d4! (наказание) ─> END
  │ NO (else)
  ◇ X == a6/a5? ──YES─> НАШ: d4 Nf3 ─> END
  │ NO (else)
  ◇ X == b6? ──YES──> НАШ: d4 ──> END
  │ NO (else)
  ◇ X == b5? ──YES──> НАШ: Bxb5! (+пешка) ─> END
  │ NO (else)
  ◇ X == f6? ──YES──> НАШ: d4! ──> END
  │ NO (else)
  ◇ X == f5? ──YES──> НАШ: exf5! ──> END
  │ NO (else)
  ◇ X == g5? ──YES──> НАШ: Qh5! ──> END
  │ NO (else)
  ◇ X == h6/h5? ─YES─> НАШ: d4 ──> END
  │ NO (else)
  └─> ELSE: невозможный ход (ошибка/пат)
```

### 1.3 Готовый код (копипаст)

```python
def white_after_e4(black_move: str) -> str:
    # black_move в SAN: "e5","c5","Nf6" ...
    if black_move == "e5":
        return "Nf3"          # Ruy Lopez / Italian
    elif black_move == "c5":
        return "Nf3"          # Sicilian -> d4 next
    elif black_move == "e6":
        return "d4"           # French
    elif black_move == "c6":
        return "d4"           # Caro-Kann
    elif black_move == "d5":
        return "exd5"         # Scandinavian: Nc3 next
    elif black_move == "d6":
        return "d4"
    elif black_move == "g6":
        return "d4"
    elif black_move == "Nf6":
        return "e5"           # Alekhine: гоним
    elif black_move == "Nc6":
        return "d4"
    elif black_move in ("Na6", "Nh6"):
        return "d4"           # крайний конь = плохой
    elif black_move in ("a6", "a5"):
        return "d4"
    elif black_move == "b6":
        return "d4"
    elif black_move == "b5":
        return "Bxb5"         # халява
    elif black_move == "f6":
        return "d4"
    elif black_move == "f5":
        return "exf5"
    elif black_move == "g5":
        return "Qh5"          # наказание
    elif black_move in ("h6", "h5"):
        return "d4"
    else:
        raise ValueError(f"ELSE: невозможный ход {black_move}")
```

### 1.4 Mermaid (рендерится в GitHub/VSCode)

```mermaid
flowchart TD
    S([START после 1.e4]) --> C1{e5?}
    C1 -- YES --> R1[Nf3]
    C1 -- ELSE --> C2{c5?}
    C2 -- YES --> R2[Nf3]
    C2 -- ELSE --> C3{e6/c6?}
    C3 -- YES --> R3[d4]
    C3 -- ELSE --> C4{d5?}
    C4 -- YES --> R4[exd5]
    C4 -- ELSE --> C5{d6/g6/b6?}
    C5 -- YES --> R5[d4]
    C5 -- ELSE --> C6{Nf6?}
    C6 -- YES --> R6[e5!]
    C6 -- ELSE --> C7{Nc6/Na6/Nh6?}
    C7 -- YES --> R7[d4!]
    C7 -- ELSE --> C8{a6/a5/h6/h5?}
    C8 -- YES --> R8[d4]
    C8 -- ELSE --> C9{b5?}
    C9 -- YES --> R9[Bxb5!]
    C9 -- ELSE --> C10{f6/f5/g5?}
    C10 -- YES --> R10[берем / Qh5!]
    C10 -- ELSE --> E([ELSE: error])
```

---

## 2. ЧАСТЬ Б: Мы черные. Все 20 первых ходов белых + наш ELSE

Принцип черных: `IF центр THEN занимаем ELSE наказываем фланг`.

| # | IF белые играют | THEN мы (else-ответ) | Идея |
|---|-----------------|----------------------|------|
| 1 | e4 | e5 (или c5) | Классика, равенство |
| 2 | d4 | Nf6 | Индийская, гибко |
| 3 | c4 | e5 / Nf6 | Английское — бьем в центр |
| 4 | Nf3 | d5 | Не даем e4 даром |
| 5 | Nc3 | d5 | То же |
| 6 | e3/d3/c3/b3 | d5 + Nf6 | Солидно — занимаем центр |
| 7 | g3/b3/f3 | d5 + e5 | Фианкетто — ставим свой центр |
| 8 | a3/a4/h3/h4 | e5/d5 | Фланг — отвечаем центром |
| 9 | b4/g4/f4 | d5! e5! | Гамбит края — бьем в центр |
| 10 | Na3/Nh3 | d5 e5 Nf6 | Крайний конь плох — центр наш |
| 11 | a4/h4-passive | d5 Nf6 e6 | Развиваемся по учебнику |
| ELSE | иное | d5 | страховка |

```python
def black_vs_any(white_move: str) -> str:
    if white_move == "e4":
        return "e5"           # или c5 на вкус
    elif white_move == "d4":
        return "Nf6"
    elif white_move == "c4":
        return "Nf6"          # или e5
    elif white_move in ("Nf3", "Nc3"):
        return "d5"
    elif white_move in ("e3","d3","c3","b3","g3","f3"):
        return "d5"           # занимаем центр
    elif white_move in ("a3","a4","h3","h4","b3"):
        return "e5"           # фланг -> центр
    elif white_move in ("b4","g4","f4","h4"):
        return "d5"           # наказываем центр
    elif white_move in ("Na3","Nh3"):
        return "d5"           # плохой конь
    else:
        return "d5"           # ELSE-страховка: всегда центр
```

```mermaid
flowchart TD
    SB([START черные]) --> W1{e4?}
    W1 -- YES --> B1[e5/c5]
    W1 -- ELSE --> W2{d4/c4?}
    W2 -- YES --> B2[Nf6]
    W2 -- ELSE --> W3{Nf3/Nc3?}
    W3 -- YES --> B3[d5]
    W3 -- ELSE --> W4{фланг a3/h4/b4/g4?}
    W4 -- YES --> B4[d5/e5! центр]
    W4 -- ELSE --> W5{Na3/Nh3?}
    W5 -- YES --> B5[d5!]
    W5 -- ELSE --> BE([ELSE: d5])
```

---

## 3. Универсальный движок глубины N (как побеждать дальше)

```text
FUNCTION choose_move(pos, depth):
  ◇ я под шахом? ──YES──> только уход/защита/взятие (3 ветки)
  │ NO (else)
  ◇ висит мат в 1 у меня? ──YES──> ставлю мат ─> WIN
  │ NO (else)
  ◇ висит мат в 1 у соперника? ─YES─> защита обязательна
  │ NO (else)
  ◇ можно взять бесплатно? ─YES──> беру IF не ловушка ELSE не беру
  │ NO (else)
  FOR каждый ход противника (до 30 веток):
    IF ход ведет к мату мне THEN вычеркиваем
    ELSE оцениваем minimax
  RETURN лучший + запасной
  ELSE (нет легальных): пат/мат -> STOP
```

```python
# Псевдо-minimax, который и есть твой "я побеждаю в любом случае":
def best_response(pos, legal_opponent_moves):
    best, best_score = None, -10**9
    for opp in legal_opponent_moves:   # вот твой перебор ВСЕХ
        if opp == "e5":
            score = 50
        elif opp == "c5":
            score = 45
        elif opp in ("Na6","Nh6","g5","f6","b5","h5"):
            score = 90  # грубые ошибки — наказываем
        else:
            score = 30  # ELSE: спокойная позиция, центр и развитие
        if score > best_score:
            best, best_score = opp, score
    return best  # ELSE-ветка уже учтена
```

---

## Как это читать

1. Находишь ход противника в таблице (Часть А если ты белый, Часть Б если черный).
2. Идешь по цепочке `ELSE` вниз до совпадения.
3. Делаешь прописанный ответ — он не обязательно мат, но всегда сохраняет центр + развитие + не зевает.
4. Дальше — рекурсия из раздела 3 на каждый следующий ход.

> Хочешь картинку PNG/SVG вместо .md — скажи, сгенерирую `scheme.png` из этого же mermaid. Хочешь глубину 2 (400 веток 20x20 после 1.e4 e5) — докручу файл до полного дерева 1.e4 x 20 ответов x наши 20 вторых ходов.
