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

// src/eval/pawns.rs

//! Pawn structure evaluation and its per-thread hash table.

use crate::eval::{
    BLACK, WHITE,
    attacks::{pawn_attacks, relative_rank, up},
    king::shelter,
    masks::{
        CENTER_MASK, DOUBLE_SUPPORTED_PAWN_MASKS, DOUBLED_PAWN_MASK, ISOLATED_PAWN_MASKS,
        PASSED_PAWN_MASKS,
    },
    trace::{Eval, NoTrace, Trace},
    value::Value,
    weights::PARAMS,
};
use laura_core::{BitBoard, PieceType, Square};
use std::fmt;

// Number of entries in the pawn hash table (power of two).
const PAWN_TABLE_ENTRIES: usize = 1 << 13;

// Highest closedness index.
pub const CLOSEDNESS_MAX: i32 = 8;

// Cached evaluation of one pawn structure.
#[derive(Clone, Copy)]
pub struct PawnEntry {
    pawns: [BitBoard; 2],
    // Structure terms (White minus Black).
    pub score: Value,
    // Extra terms that only apply when no queen is on the board.
    pub queenless: Value,
    // King shelter and pawn storms for kings (White minus Black).
    pub shelter: Value,
    kings: [Square; 2],
    // Passed pawns of each side.
    pub passed: [BitBoard; 2],
    // Squares that the pawns of each side attack or may attack after advancing.
    pub attack_span: [BitBoard; 2],
    // How closed the position is, from 0 (open) to CLOSEDNESS_MAX.
    pub closedness: i32,
}

impl PawnEntry {
    // Evaluates a pawn structure from scratch.
    fn new(pawns: [BitBoard; 2], kings: [Square; 2]) -> Self {
        let [white, black] = pawns;
        let passed: [BitBoard; 2] = [
            passed_pawns::<WHITE>(white, black),
            passed_pawns::<BLACK>(black, white),
        ];

        let mut structure: Eval<NoTrace> = Eval::default();
        structure_terms::<WHITE, _>(&mut structure, white, black, passed[WHITE]);
        structure_terms::<BLACK, _>(&mut structure, black, white, passed[BLACK]);

        let mut queenless: Eval<NoTrace> = Eval::default();
        queenless_terms::<WHITE, _>(&mut queenless, white, passed[WHITE]);
        queenless_terms::<BLACK, _>(&mut queenless, black, passed[BLACK]);

        let mut entry: PawnEntry = PawnEntry {
            pawns,
            score: structure.score,
            queenless: queenless.score,
            shelter: Value::ZERO,
            kings,
            passed,
            attack_span: [attack_span::<WHITE>(white), attack_span::<BLACK>(black)],
            closedness: closedness(white, black),
        };
        entry.set_shelter(kings);
        entry
    }

    fn set_shelter(&mut self, kings: [Square; 2]) {
        let [white, black] = self.pawns;
        let mut eval: Eval<NoTrace> = Eval::default();
        shelter::<WHITE, _>(&mut eval, kings[WHITE], white, black);
        shelter::<BLACK, _>(&mut eval, kings[BLACK], black, white);
        self.kings = kings;
        self.shelter = eval.score;
    }

    // Repeats every cached term on a tracing evaluation.
    pub fn trace<T: Trace>(&self, eval: &mut Eval<T>, queenless: bool) {
        let [white, black] = self.pawns;
        structure_terms::<WHITE, _>(eval, white, black, self.passed[WHITE]);
        structure_terms::<BLACK, _>(eval, black, white, self.passed[BLACK]);
        if queenless {
            queenless_terms::<WHITE, _>(eval, white, self.passed[WHITE]);
            queenless_terms::<BLACK, _>(eval, black, self.passed[BLACK]);
        }
        shelter::<WHITE, _>(eval, self.kings[WHITE], white, black);
        shelter::<BLACK, _>(eval, self.kings[BLACK], black, white);
    }
}

// Per-thread pawn structure cache.
pub struct PawnTable {
    entries: Box<[PawnEntry]>,
}

impl Default for PawnTable {
    fn default() -> Self {
        // Unused slots hold the evaluation of a board without pawns, which is exact
        let empty: PawnEntry = PawnEntry::new([BitBoard::EMPTY; 2], [Square::E1, Square::E8]);
        Self {
            entries: vec![empty; PAWN_TABLE_ENTRIES].into_boxed_slice(),
        }
    }
}

impl fmt::Debug for PawnTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PawnTable({} entries)", self.entries.len())
    }
}

impl PawnTable {
    // Returns the pawn evaluation, computing only what is not cached.
    #[inline(always)]
    pub fn probe(&mut self, key: u64, pawns: [BitBoard; 2], kings: [Square; 2]) -> &PawnEntry {
        let entry: &mut PawnEntry = &mut self.entries[key as usize & (PAWN_TABLE_ENTRIES - 1)];
        if entry.pawns != pawns {
            *entry = PawnEntry::new(pawns, kings);
        } else if entry.kings != kings {
            entry.set_shelter(kings);
        }
        entry
    }
}

// Pawn structure terms of one side.
fn structure_terms<const COLOR: usize, T: Trace>(
    eval: &mut Eval<T>,
    pawns: BitBoard,
    enemy_pawns: BitBoard,
    passed: BitBoard,
) {
    let connected: BitBoard = connected_pawns::<COLOR>(pawns);

    for square in pawns {
        let index: usize = square.to_index();
        let rank: usize = relative_rank::<COLOR>(square);
        let file: usize = square.file().to_index();

        eval.add::<COLOR>(&PARAMS.piece_value[PieceType::PAWN], 1);
        eval.add::<COLOR>(&PARAMS.pawn_table[index ^ (56 * (COLOR ^ 1))], 1);

        if passed.get_square(square) {
            eval.add::<COLOR>(&PARAMS.passed_pawn[rank], 1);
        }

        let isolated: bool = pawns.0 & ISOLATED_PAWN_MASKS[file] == 0;
        let backward: bool = !isolated && is_backward::<COLOR>(square, pawns, enemy_pawns);
        if isolated {
            eval.add::<COLOR>(&PARAMS.isolated_pawn, 1);
        } else if backward {
            eval.add::<COLOR>(&PARAMS.backward_pawn, 1);
        }

        // Weak pawns are easier to attack when no enemy pawn blocks their file
        let front: BitBoard =
            square.file().to_bitboard() & BitBoard(PASSED_PAWN_MASKS[COLOR][index]);
        if (isolated || backward) && (enemy_pawns & front).is_empty() {
            eval.add::<COLOR>(&PARAMS.weak_unopposed_pawn, 1);
        }

        if pawns.0 & DOUBLED_PAWN_MASK[index] != 0 {
            eval.add::<COLOR>(&PARAMS.doubled_pawn[file], 1);
        }

        if connected.get_square(square) {
            eval.add::<COLOR>(&PARAMS.connected_pawn[rank], 1);
        }

        if (pawns.0 & DOUBLE_SUPPORTED_PAWN_MASKS[COLOR][index]).count_ones() == 2 {
            eval.add::<COLOR>(&PARAMS.double_supported_pawn[rank], 1);
        }

        if CENTER_MASK & (1u64 << index) != 0 {
            eval.add::<COLOR>(&PARAMS.central_pawn, 1);
        }
    }
}

// Terms that reward advanced pawns once the queens are gone.
fn queenless_terms<const COLOR: usize, T: Trace>(
    eval: &mut Eval<T>,
    pawns: BitBoard,
    passed: BitBoard,
) {
    for square in pawns {
        let rank: usize = relative_rank::<COLOR>(square);
        eval.add::<COLOR>(&PARAMS.queenless_pawn_advance[rank], 1);
        if passed.get_square(square) {
            eval.add::<COLOR>(&PARAMS.queenless_passed_pawn[rank], 1);
        }
    }
}

fn passed_pawns<const COLOR: usize>(pawns: BitBoard, enemy_pawns: BitBoard) -> BitBoard {
    pawns
        .filter(|square| enemy_pawns.0 & PASSED_PAWN_MASKS[COLOR][square.to_index()] == 0)
        .fold(BitBoard::EMPTY, |passed, square| passed.set_square(square))
}

// Pawns that stand next to (phalanx) or are defended by (supported) another pawn.
fn connected_pawns<const COLOR: usize>(pawns: BitBoard) -> BitBoard {
    let phalanx: BitBoard = pawns.left_for::<COLOR>() | pawns.right_for::<COLOR>();
    pawns & (phalanx | pawn_attacks::<COLOR>(pawns))
}

// A backward pawn has all its neighbours ahead of it, so none of them can ever defend
// it, and its stop square is attacked or occupied by an enemy pawn.
fn is_backward<const COLOR: usize>(square: Square, pawns: BitBoard, enemy_pawns: BitBoard) -> bool {
    let index: usize = square.to_index();
    let neighbours: u64 = pawns.0 & ISOLATED_PAWN_MASKS[square.file().to_index()];

    // Neighbours level with the pawn or behind it can still support it
    if neighbours & !PASSED_PAWN_MASKS[COLOR][index] != 0 {
        return false;
    }

    let stop: usize = if COLOR == WHITE { index + 8 } else { index - 8 };
    let stoppers: u64 = DOUBLE_SUPPORTED_PAWN_MASKS[COLOR ^ 1][stop] | (1u64 << stop);
    enemy_pawns.0 & stoppers != 0
}

// Squares attacked by the pawns now or after any number of advances.
fn attack_span<const COLOR: usize>(pawns: BitBoard) -> BitBoard {
    let mut span: BitBoard = pawn_attacks::<COLOR>(pawns);
    span |= up::<COLOR>(span);
    span |= up::<COLOR>(up::<COLOR>(span));
    span | up::<COLOR>(up::<COLOR>(up::<COLOR>(up::<COLOR>(span))))
}

// Closed positions keep many pawns, have them locked head to head and have no open
// files. The starting position scores 5; a locked King's Indian center reaches 8.
fn closedness(white: BitBoard, black: BitBoard) -> i32 {
    let count: i32 = (white | black).count_bits() as i32;
    let locked: i32 = (up::<WHITE>(white) & black).count_bits() as i32;
    let files: u64 = {
        let mut files: u64 = (white | black).0;
        files |= files >> 32;
        files |= files >> 16;
        files |= files >> 8;
        files & 0xFF
    };
    let open_files: i32 = 8 - files.count_ones() as i32;

    ((count + 4 * locked - 4 * open_files) / 3).clamp(0, CLOSEDNESS_MAX)
}
