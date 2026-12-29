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

// src/eval/passed.rs

//! Passed pawns against pieces: blockade, safety of the path and king distances.

use crate::eval::{
    WHITE,
    attacks::{ALL, Attacks, distance, relative_rank},
    masks::PASSED_PAWN_MASKS,
    pawns::PawnEntry,
    trace::{Eval, Trace},
    weights::PARAMS,
};
use laura_core::{BitBoard, PieceType, Square};

// Weight of the king distances by relative rank of the pawn.
const KING_WEIGHT: [i32; 8] = [0, 0, 0, 1, 2, 4, 6, 0];

// Distances beyond this one make no difference.
const MAX_KING_DISTANCE: i32 = 5;

pub fn passed_pawns<const COLOR: usize, T: Trace>(
    eval: &mut Eval<T>,
    attacks: &Attacks,
    pawns: &PawnEntry,
) {
    let enemy: usize = COLOR ^ 1;

    for square in pawns.passed[COLOR] {
        let rank: usize = relative_rank::<COLOR>(square);
        if rank < 3 {
            continue;
        }

        let index: usize = square.to_index();
        let stop: Square = Square::from_index(if COLOR == WHITE { index + 8 } else { index - 8 });
        let stop_bitboard: BitBoard = stop.to_bitboard();
        let file: BitBoard = square.file().to_bitboard();
        let ahead: BitBoard = file & BitBoard(PASSED_PAWN_MASKS[COLOR][index]);
        let behind: BitBoard = file & !ahead & !square.to_bitboard();

        let weight: i32 = KING_WEIGHT[rank];
        let own_distance: i32 = distance(attacks.king[COLOR], stop).min(MAX_KING_DISTANCE);
        let enemy_distance: i32 = distance(attacks.king[enemy], stop).min(MAX_KING_DISTANCE);
        eval.add::<COLOR>(&PARAMS.passed_own_king, own_distance * weight);
        eval.add::<COLOR>(&PARAMS.passed_enemy_king, enemy_distance * weight);

        if (attacks.occupied & stop_bitboard).is_empty() {
            eval.add::<COLOR>(&PARAMS.passed_free[rank], 1);

            let enemy_attacks: BitBoard = attacks.by_piece[enemy][ALL];
            if (enemy_attacks & ahead).is_empty() {
                eval.add::<COLOR>(&PARAMS.passed_safe_path[rank], 1);
            }
            if (enemy_attacks & !attacks.by_piece[COLOR][ALL] & stop_bitboard).is_empty() {
                eval.add::<COLOR>(&PARAMS.passed_safe_stop[rank], 1);
            }
        }

        if !(attacks.pieces[COLOR][PieceType::ROOK] & behind).is_empty() {
            eval.add::<COLOR>(&PARAMS.passed_rook_behind, 1);
        }
    }
}
