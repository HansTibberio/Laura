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

// src/eval/threats.rs

//! Threats against enemy pieces and restriction of their mobility.

use crate::eval::{
    attacks::{ALL, Attacks, pawn_attacks, up},
    masks::RELATIVE_RANKS,
    pawns::PawnEntry,
    trace::{Eval, Trace},
    value::Value,
    weights::PARAMS,
};
use laura_core::{
    BitBoard, PieceType, Square, get_bishop_attacks, get_knight_attacks, get_rook_attacks,
};

// Threats of COLOR against the enemy.
pub fn threats<const COLOR: usize, T: Trace>(
    eval: &mut Eval<T>,
    attacks: &Attacks,
    pawns: &PawnEntry,
) {
    let enemy: usize = COLOR ^ 1;
    let ours: &[BitBoard; 7] = &attacks.by_piece[COLOR];
    let theirs: &[BitBoard; 7] = &attacks.by_piece[enemy];
    let enemy_pieces: BitBoard = attacks.sides[enemy] & !attacks.pieces[enemy][PieceType::PAWN];

    // Squares the enemy holds firmly: covered by a pawn, or twice while we cover them once
    let strong: BitBoard = theirs[PieceType::PAWN] | (attacks.twice[enemy] & !attacks.twice[COLOR]);
    let weak: BitBoard = attacks.sides[enemy] & !strong & ours[ALL];

    let by_minor: BitBoard = ours[PieceType::KNIGHT] | ours[PieceType::BISHOP];
    by_type::<COLOR, T>(
        eval,
        attacks,
        (weak | enemy_pieces) & by_minor,
        &PARAMS.threat_by_minor,
    );
    by_type::<COLOR, T>(
        eval,
        attacks,
        weak & ours[PieceType::ROOK],
        &PARAMS.threat_by_rook,
    );

    if !weak.is_empty() {
        if !(weak & ours[PieceType::KING]).is_empty() {
            eval.add::<COLOR>(&PARAMS.threat_by_king, 1);
        }
        let hanging: BitBoard = weak & (!theirs[ALL] | (enemy_pieces & attacks.twice[COLOR]));
        eval.add::<COLOR>(&PARAMS.hanging_piece, hanging.count_bits() as i32);
        eval.add::<COLOR>(
            &PARAMS.weak_queen_protection,
            (weak & theirs[PieceType::QUEEN]).count_bits() as i32,
        );
    }

    // Restriction: enemy moves into squares that we also control
    let restricted: i32 = (theirs[ALL] & !strong & ours[ALL]).count_bits() as i32;
    eval.add::<COLOR>(&PARAMS.restricted, restricted);
    eval.add::<COLOR>(&PARAMS.closed_restricted, restricted * pawns.closedness / 8);

    // Pawns that can capture a piece without being lost for free
    let own_pawns: BitBoard = attacks.pieces[COLOR][PieceType::PAWN];
    let safe: BitBoard = !theirs[ALL] | ours[ALL];
    let by_pawn: BitBoard = pawn_attacks::<COLOR>(own_pawns & safe) & enemy_pieces;
    by_type::<COLOR, T>(eval, attacks, by_pawn, &PARAMS.threat_by_pawn);

    // Pawn pushes that would attack a piece
    let mut pushes: BitBoard = up::<COLOR>(own_pawns) & !attacks.occupied;
    pushes |= up::<COLOR>(pushes & RELATIVE_RANKS[COLOR][2]) & !attacks.occupied;
    pushes &= !theirs[PieceType::PAWN] & safe;
    eval.add::<COLOR>(
        &PARAMS.threat_by_pawn_push,
        (pawn_attacks::<COLOR>(pushes) & enemy_pieces).count_bits() as i32,
    );

    // Safe squares from which a piece would attack a lone enemy queen
    let enemy_queens: BitBoard = attacks.pieces[enemy][PieceType::QUEEN];
    if enemy_queens.count_bits() == 1
        && let Some(queen) = enemy_queens.to_square()
    {
        queen_attacks::<COLOR, T>(eval, attacks, queen, strong);
    }
}

#[inline(always)]
fn queen_attacks<const COLOR: usize, T: Trace>(
    eval: &mut Eval<T>,
    attacks: &Attacks,
    queen: Square,
    strong: BitBoard,
) {
    let ours: &[BitBoard; 7] = &attacks.by_piece[COLOR];
    let safe: BitBoard = attacks.mobility_area[COLOR] & !strong;

    let knight: BitBoard = ours[PieceType::KNIGHT] & get_knight_attacks(queen);
    eval.add::<COLOR>(&PARAMS.knight_on_queen, (knight & safe).count_bits() as i32);

    let slider: BitBoard = (ours[PieceType::BISHOP] & get_bishop_attacks(queen, attacks.occupied))
        | (ours[PieceType::ROOK] & get_rook_attacks(queen, attacks.occupied));
    eval.add::<COLOR>(
        &PARAMS.slider_on_queen,
        (slider & safe & attacks.twice[COLOR]).count_bits() as i32,
    );
}

// Adds the bonus of every attacked piece, by its type.
#[inline(always)]
fn by_type<const COLOR: usize, T: Trace>(
    eval: &mut Eval<T>,
    attacks: &Attacks,
    targets: BitBoard,
    bonus: &'static [Value; 6],
) {
    if targets.is_empty() {
        return;
    }
    // The king is left out: attacks on it are checks, not threats
    let pieces: &[BitBoard] = &attacks.pieces[COLOR ^ 1][..PieceType::KING];
    for (pieces, bonus) in pieces.iter().zip(bonus) {
        let count: u32 = (targets & *pieces).count_bits();
        if count > 0 {
            eval.add::<COLOR>(bonus, count as i32);
        }
    }
}
