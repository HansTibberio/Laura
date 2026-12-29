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

// src/eval/space.rs

//! Space: safe room for our pieces behind the pawn front.

use crate::eval::{
    attacks::{ALL, Attacks, up},
    masks::{CENTER_FILES, RELATIVE_RANKS},
    pawns::PawnEntry,
    trace::{Eval, Trace},
    weights::PARAMS,
};
use laura_core::{BitBoard, PieceType};

// More pieces need more room, so the area is weighted by the square of our piece count.
// Locked pawns make the advantage permanent, which closed_space rewards.
pub fn space<const COLOR: usize, T: Trace>(
    eval: &mut Eval<T>,
    attacks: &Attacks,
    pawns: &PawnEntry,
) {
    let enemy: usize = COLOR ^ 1;
    let own_pawns: BitBoard = attacks.pieces[COLOR][PieceType::PAWN];

    let zone: BitBoard = CENTER_FILES
        & (RELATIVE_RANKS[COLOR][1] | RELATIVE_RANKS[COLOR][2] | RELATIVE_RANKS[COLOR][3]);
    let safe: BitBoard = zone & !own_pawns & !attacks.by_piece[enemy][PieceType::PAWN];

    // Squares up to three ranks behind our pawns count twice if the enemy does not see them
    let mut behind: BitBoard = own_pawns;
    behind |= down::<COLOR>(behind);
    behind |= down::<COLOR>(down::<COLOR>(behind));
    let area: i32 =
        (safe.count_bits() + (behind & safe & !attacks.by_piece[enemy][ALL]).count_bits()) as i32;

    let pieces: i32 = (attacks.sides[COLOR] & !own_pawns).count_bits() as i32;
    eval.add::<COLOR>(&PARAMS.space, area * pieces * pieces / 128);
    eval.add::<COLOR>(&PARAMS.closed_space, area * pawns.closedness / 8);
}

#[inline(always)]
fn down<const COLOR: usize>(bitboard: BitBoard) -> BitBoard {
    if COLOR == 0 {
        up::<1>(bitboard)
    } else {
        up::<0>(bitboard)
    }
}
