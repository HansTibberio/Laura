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

// src/eval/king.rs

//! King shelter and king danger.

use crate::eval::{
    WHITE,
    attacks::{ALL, Attacks, up},
    masks::{KING_FLANK, RELATIVE_RANKS},
    trace::{Eval, Trace},
    value::{S, Value},
    weights::PARAMS,
};
use laura_core::{
    BitBoard, PieceType, Square, get_bishop_attacks, get_king_attacks, get_knight_attacks,
    get_rook_attacks,
};

// Divisor of the squared middlegame danger units.
pub const DANGER_MG_DIV: i32 = 4096;
// Divisor of the endgame danger units.
pub const DANGER_EG_DIV: i32 = 16;

// Own pawn cover and enemy pawn storms on the three files around the king.
// Depends only on pawns and king squares, so it is cached with the pawn structure.
pub fn shelter<const COLOR: usize, T: Trace>(
    eval: &mut Eval<T>,
    king: Square,
    pawns: BitBoard,
    enemy_pawns: BitBoard,
) {
    // Only pawns level with the king or ahead of it matter
    let king_rank: usize = king.rank().to_index();
    let ahead: BitBoard = if COLOR == WHITE {
        BitBoard(u64::MAX << (8 * king_rank))
    } else {
        BitBoard(u64::MAX >> (8 * (7 - king_rank)))
    };

    let center: usize = king.file().to_index().clamp(1, 6);
    for file in center - 1..=center + 1 {
        let mask: BitBoard = ahead & BitBoard(0x0101_0101_0101_0101 << file);
        let own_rank: usize = nearest_rank::<COLOR>(pawns & mask);
        let enemy_rank: usize = nearest_rank::<COLOR>(enemy_pawns & mask);
        let row: usize = 8 * file.min(7 - file);

        eval.add::<COLOR>(&PARAMS.king_shelter[row + own_rank], 1);
        if own_rank != 0 && own_rank + 1 == enemy_rank {
            eval.add::<COLOR>(&PARAMS.king_storm_blocked[row + enemy_rank], 1);
        } else {
            eval.add::<COLOR>(&PARAMS.king_storm[row + enemy_rank], 1);
        }
    }

    if ((pawns | enemy_pawns) & KING_FLANK[king.file().to_index()]).is_empty() {
        eval.add::<COLOR>(&PARAMS.king_pawnless_flank, 1);
    }
}

// Relative rank of the pawn closest to COLOR's side, or 0 without pawns.
#[inline(always)]
fn nearest_rank<const COLOR: usize>(pawns: BitBoard) -> usize {
    if pawns.is_empty() {
        0
    } else if COLOR == WHITE {
        pawns.0.trailing_zeros() as usize / 8
    } else {
        pawns.0.leading_zeros() as usize / 8
    }
}

// Accumulates danger units against the king of COLOR. The attackers of the king ring
// were already added while evaluating the enemy pieces.
pub fn king_danger<const COLOR: usize, T: Trace>(eval: &mut Eval<T>, attacks: &Attacks) {
    let enemy: usize = COLOR ^ 1;
    let king: Square = attacks.king[COLOR];
    let ours: &[BitBoard; 7] = &attacks.by_piece[COLOR];
    let theirs: &[BitBoard; 7] = &attacks.by_piece[enemy];

    eval.add_danger::<COLOR>(&PARAMS.danger_base, 1);

    // Squares attacked by the enemy that only our king or queen defends, or nobody
    let weak: BitBoard = theirs[ALL]
        & !attacks.twice[COLOR]
        & (!ours[ALL] | ours[PieceType::KING] | ours[PieceType::QUEEN]);
    eval.add_danger::<COLOR>(
        &PARAMS.danger_weak_ring,
        (attacks.king_ring[COLOR] & weak).count_bits() as i32,
    );

    // Checks: safe if the square is undefended, or weak and attacked twice
    let safe: BitBoard = !attacks.sides[enemy] & (!ours[ALL] | (weak & attacks.twice[enemy]));
    let blockers: BitBoard = attacks.occupied ^ attacks.pieces[COLOR][PieceType::QUEEN];
    let diagonal: BitBoard = get_bishop_attacks(king, blockers);
    let straight: BitBoard = get_rook_attacks(king, blockers);

    let checks: [(usize, BitBoard); 4] = [
        (PieceType::KNIGHT, get_knight_attacks(king)),
        (PieceType::BISHOP, diagonal),
        (PieceType::ROOK, straight),
        (PieceType::QUEEN, diagonal | straight),
    ];
    let mut unsafe_checks: BitBoard = BitBoard::EMPTY;
    for (piece, from) in checks {
        let available: BitBoard = from & theirs[piece] & !attacks.sides[enemy];
        let count: i32 = (available & safe).count_bits() as i32;
        if count > 0 {
            eval.add_danger::<COLOR>(&PARAMS.danger_safe_check[piece], 1 + (count > 1) as i32);
        } else if piece != PieceType::QUEEN {
            unsafe_checks |= available;
        }
    }
    eval.add_danger::<COLOR>(
        &PARAMS.danger_unsafe_check,
        unsafe_checks.count_bits() as i32,
    );

    eval.add_danger::<COLOR>(
        &PARAMS.danger_blocker,
        attacks.blockers[COLOR].count_bits() as i32,
    );

    // Control of the king's flank, on our side of the board
    let camp: BitBoard = KING_FLANK[king.file().to_index()]
        & !(RELATIVE_RANKS[COLOR][5] | RELATIVE_RANKS[COLOR][6] | RELATIVE_RANKS[COLOR][7]);
    let attacked: BitBoard = camp & theirs[ALL];
    eval.add_danger::<COLOR>(
        &PARAMS.danger_flank_attack,
        (attacked.count_bits() + (attacked & attacks.twice[enemy]).count_bits()) as i32,
    );
    eval.add_danger::<COLOR>(
        &PARAMS.danger_flank_defense,
        (camp & ours[ALL]).count_bits() as i32,
    );

    if attacks.pieces[enemy][PieceType::QUEEN].is_empty() {
        eval.add_danger::<COLOR>(&PARAMS.danger_no_queen, 1);
    }
    if !(ours[PieceType::KNIGHT] & get_king_attacks(king)).is_empty() {
        eval.add_danger::<COLOR>(&PARAMS.danger_knight_defender, 1);
    }

    // Own pawns on the two ranks in front of the king, on its three files
    let king_bitboard: BitBoard = king.to_bitboard();
    let row: BitBoard =
        king_bitboard | king_bitboard.left_for::<COLOR>() | king_bitboard.right_for::<COLOR>();
    let front: BitBoard = up::<COLOR>(row | up::<COLOR>(row));
    let shield: u32 = (attacks.pieces[COLOR][PieceType::PAWN] & front).count_bits();
    eval.add_danger::<COLOR>(&PARAMS.danger_shield[shield.min(3) as usize], 1);
}

// Converts the danger units against a king into the penalty for its side.
#[inline(always)]
pub fn danger_penalty(danger: Value) -> Value {
    let mg: i32 = danger.mg().max(0);
    let eg: i32 = danger.eg().max(0);
    S(mg * mg / DANGER_MG_DIV, eg / DANGER_EG_DIV)
}
