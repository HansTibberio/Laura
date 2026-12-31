/*
    Laura: A multi-threaded UCI chess engine written in Rust.

    Copyright (C) 2024-2026 HansTibberio <hanstiberio@proton.me>

    Laura is free software: you can redistribute it and/or modify
    it under the terms of the GNU General Public License as published by
    the Free Software Foundation, either version 3 of the License, or
    (at your option) any later version.

    Laura is distributed in the hope that it will be useful,
    but WITHOUT ANY WARRANTY; without even the implied warranty of
    MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
    GNU General Public License for more details.

    You should have received a copy of the GNU General Public License
    along with Laura. If not, see <https://www.gnu.org/licenses/>.
*/

// src/tables.rs

//! Search tables for move ordering.

use crate::config::{
    CORR_HIST_LIMIT, CORR_HIST_SIZE, HIST_CLAMP, HIST_DEPTH_MAX, KILLER_SLOTS, MAX_PLY,
    PAWN_HIST_SIZE, QUIET_BONUS_MULT, QUIET_MALUS_MULT,
};
use laura_core::{BitBoard, Color, Move, Piece, PieceType, Square};

// Killer Moves
#[derive(Debug)]
pub struct KillerMoves {
    table: [[Option<Move>; KILLER_SLOTS]; MAX_PLY],
}

impl Default for KillerMoves {
    fn default() -> Self {
        Self {
            table: [[None; KILLER_SLOTS]; MAX_PLY],
        }
    }
}

impl KillerMoves {
    #[inline(always)]
    pub fn store(&mut self, ply: usize, mv: Move) {
        if self.table[ply][0] != Some(mv) {
            self.table[ply][1] = self.table[ply][0];
            self.table[ply][0] = Some(mv);
        }
    }

    #[inline(always)]
    pub fn get(&self, ply: usize) -> [Option<Move>; KILLER_SLOTS] {
        self.table[ply]
    }
}

// History Table
// Butterfly history indexed by threats: [side_to_move][from attacked][to attacked][from][to].
// The two bits tell whether the origin and the destination are attacked by the opponent,
// so escapes, safe moves and moves that offer the piece keep separate statistics.
// 2 * 2 * 2 * 64 * 64 * 2 bytes = 64 KB per thread.
#[derive(Debug, Copy, Clone)]
pub struct HistoryTable {
    table: [[[[[i16; 64]; 64]; 2]; 2]; 2],
}

impl Default for HistoryTable {
    fn default() -> Self {
        Self {
            table: [[[[[0; 64]; 64]; 2]; 2]; 2],
        }
    }
}

impl HistoryTable {
    // Updates the move that causes the beta cutoff
    #[inline(always)]
    pub fn update_cutoff(&mut self, mv: Move, depth: usize, color: Color, threats: BitBoard) {
        let bonus: i32 = history_bonus(depth as i32, QUIET_BONUS_MULT);
        self.add_score(mv, color, threats, bonus);
    }

    // Penalizes the moves that were searched but didn't cause a beta cutoff
    #[inline(always)]
    pub fn update_non_cutoffs(
        &mut self,
        quiets: &[Move],
        depth: usize,
        color: Color,
        threats: BitBoard,
    ) {
        let penalty: i32 = -history_bonus(depth as i32, QUIET_MALUS_MULT);
        for &mv in quiets {
            self.add_score(mv, color, threats, penalty);
        }
    }

    // Gets the score of a Move, threats are the squares attacked by the opponent.
    #[inline(always)]
    pub fn get_score(&self, mv: Move, color: Color, threats: BitBoard) -> i32 {
        let from: usize = mv.get_src() as usize;
        let to: usize = mv.get_dest() as usize;
        let from_attacked: usize = threats.get_square(mv.get_src()) as usize;
        let to_attacked: usize = threats.get_square(mv.get_dest()) as usize;

        self.table[color as usize][from_attacked][to_attacked][from][to] as i32
    }

    // Adds a score (bonus or penalties) to a move
    #[inline(always)]
    pub fn add_score(&mut self, mv: Move, color: Color, threats: BitBoard, delta: i32) {
        let from: usize = mv.get_src() as usize;
        let to: usize = mv.get_dest() as usize;
        let from_attacked: usize = threats.get_square(mv.get_src()) as usize;
        let to_attacked: usize = threats.get_square(mv.get_dest()) as usize;

        let entry: &mut i16 = &mut self.table[color as usize][from_attacked][to_attacked][from][to];
        *entry = gravity(*entry as i32, delta) as i16;
    }
}

// Countermove Table
// Indexed by the previous move: [moved piece (with color)][destination square].
// Using the colored piece avoids mixing white and black refutations in the same slot.
#[derive(Debug, Copy, Clone)]
pub struct CountermoveTable {
    table: [Option<Move>; Piece::NUM_PIECES * 64],
}

impl Default for CountermoveTable {
    fn default() -> Self {
        Self {
            table: [None; Piece::NUM_PIECES * 64],
        }
    }
}

impl CountermoveTable {
    #[inline(always)]
    pub fn store(&mut self, prev: ContKey, response: Move) {
        self.table[prev] = Some(response);
    }

    #[inline(always)]
    pub fn get(&self, prev: ContKey) -> Option<Move> {
        self.table[prev]
    }
}

// Key into the continuation history: identifies the (piece, to) of a previous move.
// It is piece_index * 64 + to_square.
pub type ContKey = usize;

// Key used when there is no previous move (root boundary or null move). It selects an
// extra sub-table that is never written, so readers get zeros without any branch.
pub const NO_CONT_KEY: ContKey = Piece::NUM_PIECES * 64;
const CONT_KEYS: usize = NO_CONT_KEY + 1;

// Sub-table addressed by the current move: [piece][to].
type PieceToHistory = [[i16; 64]; Piece::NUM_PIECES];

// Continuation History
// [prev_piece][prev_to][curr_piece][curr_to], flattened on the first two indices.
// Pieces carry color: 12 * 64 * 12 * 64 * 2 bytes = 1.13 MB per thread.
#[derive(Debug)]
pub struct ContinuationHistory {
    table: Box<[PieceToHistory]>,
}

impl Default for ContinuationHistory {
    fn default() -> Self {
        // Allocated through a Vec so the 1.13 MB array is never built on the stack.
        Self {
            table: vec![[[0; 64]; Piece::NUM_PIECES]; CONT_KEYS].into_boxed_slice(),
        }
    }
}

impl ContinuationHistory {
    #[inline(always)]
    pub fn key(prev_piece: Piece, prev_to: Square) -> ContKey {
        prev_piece.to_index() * 64 + prev_to.to_index()
    }

    #[inline(always)]
    pub fn get_score(&self, key: ContKey, piece: Piece, mv: Move) -> i32 {
        unsafe {
            *self
                .table
                .get_unchecked(key)
                .get_unchecked(piece.to_index())
                .get_unchecked(mv.get_dest().to_index()) as i32
        }
    }

    #[inline(always)]
    pub fn add_score(&mut self, key: ContKey, piece: Piece, mv: Move, delta: i32) {
        if key == NO_CONT_KEY {
            return;
        }
        let entry: &mut i16 = &mut self.table[key][piece.to_index()][mv.get_dest().to_index()];
        *entry = gravity(*entry as i32, delta) as i16;
    }
}

// Pawn History
// [pawn_key % PAWN_HIST_SIZE][piece][to]. Quiet move statistics conditioned on the
// pawn structure: pieces carry color, so the side to move is implicit in the index.
// Entries are i16 (gravity keeps them within +-HIST_CLAMP), so twice the buckets fit
// in the same memory: 1024 * 12 * 64 * 2 bytes = 1.5 MB per thread.
type PawnPieceToHistory = [[i16; 64]; Piece::NUM_PIECES];

#[derive(Debug)]
pub struct PawnHistory {
    table: Box<[PawnPieceToHistory]>,
}

const _: () = assert!(PAWN_HIST_SIZE.is_power_of_two());
const _: () = assert!(HIST_CLAMP <= i16::MAX as i32);

impl Default for PawnHistory {
    fn default() -> Self {
        // Allocated through a Vec so the array is never built on the stack.
        Self {
            table: vec![[[0; 64]; Piece::NUM_PIECES]; PAWN_HIST_SIZE].into_boxed_slice(),
        }
    }
}

impl PawnHistory {
    #[inline(always)]
    fn index(pawn_key: u64) -> usize {
        pawn_key as usize & (PAWN_HIST_SIZE - 1)
    }

    #[inline(always)]
    pub fn get_score(&self, pawn_key: u64, piece: Piece, mv: Move) -> i32 {
        unsafe {
            *self
                .table
                .get_unchecked(Self::index(pawn_key))
                .get_unchecked(piece.to_index())
                .get_unchecked(mv.get_dest().to_index()) as i32
        }
    }

    // Same gravity as the i32 tables, computed in i32 and stored back as i16.
    #[inline(always)]
    pub fn add_score(&mut self, pawn_key: u64, piece: Piece, mv: Move, delta: i32) {
        let entry: &mut i16 =
            &mut self.table[Self::index(pawn_key)][piece.to_index()][mv.get_dest().to_index()];
        *entry = gravity(*entry as i32, delta) as i16;
    }
}

// Capture History
// [moving piece (with color)][to][captured piece type].
// Quiet queen promotions use the King slot as "nothing captured", since a king is never captured.
#[derive(Debug, Clone)]
pub struct CaptureHistory {
    table: Box<[[[i32; 6]; 64]; Piece::NUM_PIECES]>,
}

impl Default for CaptureHistory {
    fn default() -> Self {
        Self {
            table: Box::new([[[0; 6]; 64]; Piece::NUM_PIECES]),
        }
    }
}

impl CaptureHistory {
    #[inline(always)]
    pub fn get_score(&self, piece: Piece, mv: Move, captured: PieceType) -> i32 {
        self.table[piece.to_index()][mv.get_dest().to_index()][captured as usize]
    }

    #[inline(always)]
    pub fn add_score(&mut self, piece: Piece, mv: Move, captured: PieceType, delta: i32) {
        let entry: &mut i32 =
            &mut self.table[piece.to_index()][mv.get_dest().to_index()][captured as usize];
        *entry = gravity(*entry, delta);
    }
}

// Hashed keys of the position components used to index the correction histories.
#[derive(Debug, Default, Copy, Clone)]
pub struct CorrKeys {
    pub pawn: u64,
    // Indexed by color: knights, bishops, rooks, queens and king of that side.
    pub non_pawn: [u64; 2],
    // Knights and bishops of both colors.
    pub minor: u64,
    // Rooks and queens of both colors.
    pub major: u64,
}

// Correction History
// [side_to_move][key % CORR_HIST_SIZE]. Each entry tracks the signed error of the
// static evaluation (search score - static eval) for positions sharing a key.
#[derive(Debug, Clone)]
pub struct CorrectionHistory {
    table: Box<[[i16; CORR_HIST_SIZE]; 2]>,
}

const _: () = assert!(CORR_HIST_SIZE.is_power_of_two());

impl Default for CorrectionHistory {
    fn default() -> Self {
        Self {
            table: Box::new([[0; CORR_HIST_SIZE]; 2]),
        }
    }
}

impl CorrectionHistory {
    #[inline(always)]
    pub fn get(&self, side: Color, key: u64) -> i32 {
        let index: usize = key as usize & (CORR_HIST_SIZE - 1);
        unsafe { *self.table[side as usize].get_unchecked(index) as i32 }
    }

    #[inline(always)]
    pub fn update(&mut self, side: Color, key: u64, bonus: i32) {
        let index: usize = key as usize & (CORR_HIST_SIZE - 1);
        let entry: &mut i16 = &mut self.table[side as usize][index];
        *entry = corr_gravity(*entry as i32, bonus) as i16;
    }
}

// Correction gravity: same shape as the history gravity, bounded by CORR_HIST_LIMIT.
#[inline(always)]
fn corr_gravity(old: i32, bonus: i32) -> i32 {
    (old + bonus - (old * bonus.abs()) / CORR_HIST_LIMIT).clamp(-CORR_HIST_LIMIT, CORR_HIST_LIMIT)
}

// Sub-table addressed by the last move: [piece][to].
type PieceToCorrection = [[i16; 64]; Piece::NUM_PIECES];

// Continuation Correction History
// [context_piece][context_to][last_piece][last_to], flattened on the first two indices.
// The context is the move played 2 or 4 plies back, the last move is the one leading
// to the current node. 12 * 64 * 12 * 64 * 2 bytes = 1.125 MB per thread.
#[derive(Debug)]
pub struct ContinuationCorrectionHistory {
    table: Box<[PieceToCorrection]>,
}

impl Default for ContinuationCorrectionHistory {
    fn default() -> Self {
        // Allocated through a Vec so the array is never built on the stack.
        Self {
            table: vec![[[0; 64]; Piece::NUM_PIECES]; CONT_KEYS].into_boxed_slice(),
        }
    }
}

impl ContinuationCorrectionHistory {
    #[inline(always)]
    pub fn get(&self, context: ContKey, last: ContKey) -> i32 {
        unsafe {
            *self
                .table
                .get_unchecked(context)
                .get_unchecked(last / 64)
                .get_unchecked(last % 64) as i32
        }
    }

    #[inline(always)]
    pub fn update(&mut self, context: ContKey, last: ContKey, bonus: i32) {
        if context == NO_CONT_KEY {
            return;
        }
        let entry: &mut i16 = &mut self.table[context][last / 64][last % 64];
        *entry = corr_gravity(*entry as i32, bonus) as i16;
    }
}

// History gravity: bonuses shrink as the entry approaches the clamp.
#[inline(always)]
fn gravity(old: i32, delta: i32) -> i32 {
    (old + delta - (old * delta.abs()) / HIST_CLAMP).clamp(-HIST_CLAMP, HIST_CLAMP)
}

// History update size for a cutoff at this depth: mult * (d * d + 2 * d - 2),
// with d capped at HIST_DEPTH_MAX. Each table passes its own bonus or malus multiplier.
#[inline(always)]
pub fn history_bonus(depth: i32, mult: i32) -> i32 {
    let depth: i32 = depth.min(HIST_DEPTH_MAX);
    mult * (depth * depth + (2 * depth) - 2)
}
