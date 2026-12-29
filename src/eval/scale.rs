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

// src/eval/scale.rs

//! Endgame scale factor: how much of an endgame advantage can really be converted.

use crate::eval::{attacks::Attacks, pawns::PawnEntry};
use laura_core::{BitBoard, PieceType};

// Scale of an advantage that keeps all of its value.
pub const SCALE_NORMAL: i32 = 128;

// Non-pawn material by piece type, in the units of the game phase.
pub const NON_PAWN_VALUE: [i32; 6] = [0, 781, 825, 1276, 2538, 0];

// Scale factor, out of SCALE_NORMAL, when strong has the endgame advantage.
pub fn scale_factor(attacks: &Attacks, pawns: &PawnEntry, strong: usize) -> i32 {
    let material = |color: usize| -> i32 {
        (PieceType::KNIGHT..=PieceType::QUEEN)
            .map(|piece| attacks.pieces[color][piece].count_bits() as i32 * NON_PAWN_VALUE[piece])
            .sum()
    };
    let weak: usize = strong ^ 1;
    let strong_material: i32 = material(strong);
    let weak_material: i32 = material(weak);
    let strong_pawns: i32 = attacks.pieces[strong][PieceType::PAWN].count_bits() as i32;

    // Without pawns, at least a rook more than a minor piece is needed to win
    let bishop: i32 = NON_PAWN_VALUE[PieceType::BISHOP];
    if strong_pawns == 0 && strong_material - weak_material <= bishop {
        return if strong_material < NON_PAWN_VALUE[PieceType::ROOK] {
            0
        } else if weak_material <= bishop {
            8
        } else {
            28
        };
    }

    // Opposite-colored bishops: far more drawish when they are the only pieces left
    let bishops: BitBoard =
        attacks.pieces[strong][PieceType::BISHOP] | attacks.pieces[weak][PieceType::BISHOP];
    let opposite: bool = attacks.pieces[strong][PieceType::BISHOP].count_bits() == 1
        && attacks.pieces[weak][PieceType::BISHOP].count_bits() == 1
        && (bishops & BitBoard::LIGHT_SQUARES).count_bits() == 1;
    if opposite {
        return if strong_material == bishop && weak_material == bishop {
            44 + 8 * pawns.passed[strong].count_bits() as i32
        } else {
            let pieces: BitBoard = attacks.sides[strong] & !attacks.pieces[strong][PieceType::PAWN];
            (72 + 8 * pieces.count_bits() as i32).min(SCALE_NORMAL)
        };
    }

    // Few pawns are harder to convert
    (76 + 14 * strong_pawns).min(SCALE_NORMAL)
}
