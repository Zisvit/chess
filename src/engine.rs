//! Поиск: минимакс с альфа-бета отсечением, quiescence, транспозиционная таблица.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::board::Position;
use crate::eval::evaluate;
use crate::hash::hash_position;
use crate::moves::{generate_legal, is_capture, make_move, Move};
use crate::rules::in_check;

/// Оценка мата: победа за N полуходов.
pub const MATE: i32 = 30_000;
/// Бесконечность.
const INF: i32 = i32::MAX / 2;
/// Максимальная глубина рекурсии (для массива killer'ов).
const MAX_PLY: usize = 64;

/// Ограничения поиска.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Максимальная глубина.
    pub depth: u32,
    /// Лимит времени на ход, мс (0 — без лимита).
    pub movetime_ms: u64,
}

impl Limits {
    pub fn new(depth: u32, movetime_ms: u64) -> Limits {
        Limits { depth, movetime_ms }
    }
}

/// Результат поиска.
#[derive(Clone, Debug)]
pub struct SearchResult {
    pub best: Option<Move>,
    /// Оценка лучшего хода в центах пешки со стороны ходящего.
    pub score: i32,
    pub nodes: u64,
    /// Глубина, на которой поиск завершился полностью.
    pub depth: u32,
    pub elapsed_ms: u64,
    /// Текстовое объяснение хода.
    pub reason: String,
}

#[derive(Clone, Copy)]
struct TTEntry {
    depth: i32,
    score: i32,
    /// 0 — точная, 1 — нижняя граница, 2 — верхняя граница.
    flag: u8,
    best: Option<Move>,
}

/// Поисковик.
pub struct Searcher {
    tt: HashMap<u64, TTEntry>,
    killers: Vec<[Option<Move>; 2]>,
    history: HashMap<u64, i32>,
    nodes: u64,
    deadline: Option<Instant>,
    aborted: bool,
}

impl Default for Searcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Searcher {
    pub fn new() -> Searcher {
        Searcher {
            tt: HashMap::new(),
            killers: vec![[None; 2]; MAX_PLY],
            history: HashMap::new(),
            nodes: 0,
            deadline: None,
            aborted: false,
        }
    }

    /// Ищет лучший ход для стороны, которая ходит.
    pub fn search(&mut self, pos: &Position, limits: Limits) -> SearchResult {
        let start = Instant::now();
        self.nodes = 0;
        self.aborted = false;
        self.tt.clear();
        self.killers = vec![[None; 2]; MAX_PLY];
        self.history.clear();
        self.deadline = if limits.movetime_ms > 0 {
            Some(start + Duration::from_millis(limits.movetime_ms))
        } else {
            None
        };

        let max_depth = limits.depth.max(1);
        let mut best: Option<Move> = None;
        let mut best_score = 0;
        let mut done_depth = 0u32;

        for depth in 1..=max_depth {
            let (score, mv) = self.search_root(pos, depth as i32);
            if self.aborted {
                break;
            }
            if mv.is_some() {
                best = mv;
            }
            best_score = score;
            done_depth = depth;
            if best.is_none() {
                break;
            }
            if best_score.abs() >= MATE - 100 {
                break; // найден мат — дальше искать незачем
            }
            if self.out_of_time() {
                break;
            }
        }

        let reason = match best {
            Some(mv) => format!(
                "минимакс d{}: {}{}",
                done_depth,
                format_score(best_score),
                format!(" ({})", mv.uci())
            ),
            None => "нет легальных ходов".to_string(),
        };

        SearchResult {
            best,
            score: best_score,
            nodes: self.nodes,
            depth: done_depth,
            elapsed_ms: start.elapsed().as_millis() as u64,
            reason,
        }
    }

    fn out_of_time(&self) -> bool {
        match self.deadline {
            Some(d) => Instant::now() >= d,
            None => false,
        }
    }

    fn check_time(&mut self) {
        if self.nodes % 1024 == 0 && self.out_of_time() {
            self.aborted = true;
        }
    }

    fn search_root(&mut self, pos: &Position, depth: i32) -> (i32, Option<Move>) {
        let moves = generate_legal(pos);
        if moves.is_empty() {
            return (if in_check(pos, pos.turn) { -MATE } else { 0 }, None);
        }
        let ordered = self.order_moves(pos, moves, 0);
        let mut alpha = -INF;
        let beta = INF;
        let mut best_score = -INF;
        let mut best_move: Option<Move> = None;

        for mv in ordered {
            let np = make_move(pos, &mv);
            let score = -self.alpha_beta(&np, depth - 1, -beta, -alpha, 1);
            if self.aborted {
                break;
            }
            if score > best_score {
                best_score = score;
                best_move = Some(mv);
            }
            if score > alpha {
                alpha = score;
            }
        }
        (best_score, best_move)
    }

    fn alpha_beta(
        &mut self,
        pos: &Position,
        depth: i32,
        mut alpha: i32,
        beta: i32,
        ply: u32,
    ) -> i32 {
        self.nodes += 1;
        self.check_time();
        if self.aborted {
            return alpha;
        }
        if depth <= 0 {
            return self.quiescence(pos, alpha, beta, ply);
        }

        let alpha_orig = alpha;
        let key = hash_position(pos);
        let mut tt_move: Option<Move> = None;
        if let Some(entry) = self.tt.get(&key).copied() {
            tt_move = entry.best;
            if entry.depth >= depth {
                match entry.flag {
                    0 => return entry.score,
                    1 => {
                        if entry.score <= alpha {
                            return entry.score;
                        }
                    }
                    2 => {
                        if entry.score >= beta {
                            return entry.score;
                        }
                    }
                    _ => {}
                }
            }
        }

        let moves = generate_legal(pos);
        if moves.is_empty() {
            return if in_check(pos, pos.turn) {
                -MATE + ply as i32
            } else {
                0
            };
        }

        let ordered = self.order_moves_with(pos, moves, ply, tt_move);
        let mut best_score = -INF;
        let mut best_move: Option<Move> = None;

        for mv in ordered {
            let np = make_move(pos, &mv);
            let score = -self.alpha_beta(&np, depth - 1, -beta, -alpha, ply + 1);
            if self.aborted {
                return best_score;
            }
            if score > best_score {
                best_score = score;
                best_move = Some(mv);
            }
            if score > alpha {
                alpha = score;
            }
            if alpha >= beta {
                self.record_cutoff(mv, pos, depth, ply);
                break;
            }
        }

        let flag = if best_score <= alpha_orig {
            1
        } else if best_score >= beta {
            2
        } else {
            0
        };
        self.tt.insert(
            key,
            TTEntry {
                depth,
                score: best_score,
                flag,
                best: best_move,
            },
        );
        best_score
    }

    fn quiescence(&mut self, pos: &Position, mut alpha: i32, beta: i32, ply: u32) -> i32 {
        self.nodes += 1;
        self.check_time();
        if self.aborted {
            return alpha;
        }
        let stand_pat = evaluate(pos);
        if stand_pat >= beta {
            return beta;
        }
        if stand_pat > alpha {
            alpha = stand_pat;
        }

        let captures: Vec<Move> = generate_legal(pos)
            .into_iter()
            .filter(|m| is_capture(pos, m) || m.promo.is_some())
            .collect();
        if captures.is_empty() {
            return alpha;
        }

        let ordered = self.order_captures(pos, captures);
        for mv in ordered {
            let np = make_move(pos, &mv);
            let score = -self.quiescence(&np, -beta, -alpha, ply + 1);
            if self.aborted {
                return alpha;
            }
            if score >= beta {
                return beta;
            }
            if score > alpha {
                alpha = score;
            }
        }
        alpha
    }

    /// Killer/history при отсечении по бета.
    fn record_cutoff(&mut self, mv: Move, pos: &Position, depth: i32, ply: u32) {
        if !is_capture(pos, &mv) && mv.promo.is_none() {
            if (ply as usize) < MAX_PLY {
                let slot = if self.killers[ply as usize][0] != Some(mv) {
                    0
                } else {
                    1
                };
                self.killers[ply as usize][slot] = Some(mv);
            }
            let key = move_key(mv);
            *self.history.entry(key).or_insert(0) += depth * depth;
        }
    }

    fn order_moves(&mut self, pos: &Position, moves: Vec<Move>, ply: u32) -> Vec<Move> {
        self.order_moves_with(pos, moves, ply, None)
    }

    fn order_moves_with(
        &mut self,
        pos: &Position,
        moves: Vec<Move>,
        ply: u32,
        tt_move: Option<Move>,
    ) -> Vec<Move> {
        let killers = self.killers[(ply as usize).min(MAX_PLY - 1)];
        let mut scored: Vec<(i32, Move)> = moves
            .into_iter()
            .map(|mv| {
                let mut s = 0;
                if tt_move == Some(mv) {
                    s += 1_000_000;
                }
                if let Some(target) = pos.squares[mv.to as usize] {
                    let victim = target.kind.value();
                    let attacker = pos.squares[mv.from as usize]
                        .map(|p| p.kind.value())
                        .unwrap_or(0);
                    s += 100_000 + victim * 10 - attacker;
                } else if mv.promo.is_some() {
                    s += 90_000;
                }
                if killers[0] == Some(mv) {
                    s += 80_000;
                } else if killers[1] == Some(mv) {
                    s += 79_000;
                }
                s += *self.history.get(&move_key(mv)).unwrap_or(&0);
                (s, mv)
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        scored.into_iter().map(|(_, mv)| mv).collect()
    }

    fn order_captures(&mut self, pos: &Position, moves: Vec<Move>) -> Vec<Move> {
        let mut scored: Vec<(i32, Move)> = moves
            .into_iter()
            .map(|mv| {
                let mut s = 0;
                if let Some(target) = pos.squares[mv.to as usize] {
                    let victim = target.kind.value();
                    let attacker = pos.squares[mv.from as usize]
                        .map(|p| p.kind.value())
                        .unwrap_or(0);
                    s += victim * 10 - attacker;
                } else {
                    s += 90_000; // превращение
                }
                (s, mv)
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        scored.into_iter().map(|(_, mv)| mv).collect()
    }
}

/// Ключ хода для таблицы истории.
fn move_key(mv: Move) -> u64 {
    (mv.from as u64) << 16 | (mv.to as u64) << 8 | mv.promo.map(|p| p.index() as u64).unwrap_or(0)
}

/// Человекочитаемая оценка: «+0.42» / «-1.10» / «мат через 3».
pub fn format_score(score: i32) -> String {
    if score.abs() >= MATE - 100 {
        let n = (MATE - score.abs()) / 2;
        return if score > 0 {
            format!("мат через {n}")
        } else {
            format!("проигрыш через {n}")
        };
    }
    format!("{:+.2}", score as f64 / 100.0)
}
