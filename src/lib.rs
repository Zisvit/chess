//! Терминальные шахматы: доска, правила, оценка, поиск, UI.
//!
//! Крейс без внешних зависимостей: вся логика — на `std`.

pub mod board;
pub mod book;
pub mod config;
pub mod engine;
pub mod eval;
pub mod hash;
pub mod moves;
pub mod pgn;
pub mod render;
pub mod rules;
pub mod san;
pub mod theme;
pub mod ui;
