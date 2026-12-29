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

// src/eval/pieces.rs

//! Knight, bishop, rook and queen evaluation.

use crate::eval::{
    attacks::{Attacks, distance, relative_rank, up},
    masks::{
        CENTER_FILES, CENTER_SQUARES, DOUBLE_SUPPORTED_PAWN_MASKS, OUTPOST_MASK, ROOK_OUTPOST_MASK,
    },
    pawns::PawnEntry,
    trace::{Eval, Trace},
    value::Value,
    weights::PARAMS,
};
use laura_core::{
    BitBoard, PieceType, Square, get_bishop_attacks, get_bishop_rays, get_king_attacks,
    get_knight_attacks, get_rook_attacks,
};

// Rook mobility at or below which it may be trapped by its own king.
const TRAPPED_ROOK_MOBILITY: usize = 3;

// Evaluates every knight, bishop, rook and queen of COLOR.
pub fn pieces<const COLOR: usize, T: Trace>(
    eval: &mut Eval<T>,
    attacks: &mut Attacks,
    pawns: &PawnEntry,
) {
    knights::<COLOR, T>(eval, attacks, pawns);
    bishops::<COLOR, T>(eval, attacks, pawns);
    rooks::<COLOR, T>(eval, attacks, pawns);
    queens::<COLOR, T>(eval, attacks);
}

// Terms shared by all pieces: material, placement, mobility and king pressure.
// Returns the mobility of the piece.
#[inline(always)]
fn common<const COLOR: usize, T: Trace>(
    eval: &mut Eval<T>,
    attacks: &mut Attacks,
    piece: usize,
    square: Square,
    targets: BitBoard,
    table: &'static [Value; 64],
    mobility: &'static [Value],
) -> usize {
    let enemy: usize = COLOR ^ 1;
    let targets: BitBoard = attacks.restrict_to_pin(COLOR, square, targets);
    attacks.register(COLOR, piece, targets);

    eval.add::<COLOR>(&PARAMS.piece_value[piece], 1);
    eval.add::<COLOR>(&table[square.to_index() ^ (56 * (COLOR ^ 1))], 1);

    let count: usize = (targets & attacks.mobility_area[COLOR]).count_bits() as usize;
    eval.add::<COLOR>(&mobility[count], 1);

    if attacks.blockers[COLOR].get_square(square) {
        eval.add::<COLOR>(&PARAMS.pinned_piece[piece], 1);
    }

    if !(targets & attacks.king_ring[enemy]).is_empty() {
        let adjacent: BitBoard = targets & get_king_attacks(attacks.king[enemy]);
        // Danger is charged to the enemy king
        if COLOR == 0 {
            eval.add_danger::<1>(&PARAMS.danger_attacker[piece], 1);
            eval.add_danger::<1>(&PARAMS.danger_ring_attack, adjacent.count_bits() as i32);
        } else {
            eval.add_danger::<0>(&PARAMS.danger_attacker[piece], 1);
            eval.add_danger::<0>(&PARAMS.danger_ring_attack, adjacent.count_bits() as i32);
        }
    }

    count
}

// Outpost squares: advanced squares of zone that a pawn supports and that no enemy
// pawn can ever attack.
#[inline(always)]
fn outpost_squares<const COLOR: usize>(
    attacks: &Attacks,
    pawns: &PawnEntry,
    zone: BitBoard,
) -> BitBoard {
    zone & attacks.by_piece[COLOR][PieceType::PAWN] & !pawns.attack_span[COLOR ^ 1]
}

// Outpost bonus, once per supporting pawn.
#[inline(always)]
fn outpost<const COLOR: usize, T: Trace>(
    eval: &mut Eval<T>,
    attacks: &Attacks,
    square: Square,
    bonus: &'static [Value; 8],
) {
    let own_pawns: BitBoard = attacks.pieces[COLOR][PieceType::PAWN];
    let supporters: u32 =
        (own_pawns.0 & DOUBLE_SUPPORTED_PAWN_MASKS[COLOR][square.to_index()]).count_ones();
    eval.add::<COLOR>(&bonus[relative_rank::<COLOR>(square)], supporters as i32);
}

// Terms shared by knights and bishops.
#[inline(always)]
fn minor<const COLOR: usize, T: Trace>(
    eval: &mut Eval<T>,
    attacks: &Attacks,
    square: Square,
    kind: usize,
) {
    let all_pawns: BitBoard =
        attacks.pieces[0][PieceType::PAWN] | attacks.pieces[1][PieceType::PAWN];
    if !(up::<COLOR>(square.to_bitboard()) & all_pawns).is_empty() {
        eval.add::<COLOR>(&PARAMS.minor_behind_pawn, 1);
    }
    eval.add::<COLOR>(
        &PARAMS.king_protector[kind],
        distance(square, attacks.king[COLOR]),
    );
}

fn knights<const COLOR: usize, T: Trace>(
    eval: &mut Eval<T>,
    attacks: &mut Attacks,
    pawns: &PawnEntry,
) {
    let outposts: BitBoard = outpost_squares::<COLOR>(attacks, pawns, OUTPOST_MASK[COLOR]);

    for square in attacks.pieces[COLOR][PieceType::KNIGHT] {
        let targets: BitBoard = get_knight_attacks(square);
        common::<COLOR, T>(
            eval,
            attacks,
            PieceType::KNIGHT,
            square,
            targets,
            &PARAMS.knight_table,
            &PARAMS.knight_mobility,
        );
        minor::<COLOR, T>(eval, attacks, square, 0);
        eval.add::<COLOR>(&PARAMS.closed_knight[pawns.closedness as usize], 1);

        if outposts.get_square(square) {
            outpost::<COLOR, T>(eval, attacks, square, &PARAMS.knight_outpost);
            eval.add::<COLOR>(&PARAMS.closed_outpost, pawns.closedness);
        } else if !(targets & outposts & !attacks.sides[COLOR]).is_empty() {
            eval.add::<COLOR>(&PARAMS.knight_reachable_outpost, 1);
        }
    }
}

fn bishops<const COLOR: usize, T: Trace>(
    eval: &mut Eval<T>,
    attacks: &mut Attacks,
    pawns: &PawnEntry,
) {
    let bishops: BitBoard = attacks.pieces[COLOR][PieceType::BISHOP];
    if bishops.is_empty() {
        return;
    }

    if !(bishops & BitBoard::LIGHT_SQUARES).is_empty()
        && !(bishops & BitBoard::DARK_SQUARES).is_empty()
    {
        eval.add::<COLOR>(&PARAMS.bishop_pair, 1);
    }

    let outposts: BitBoard = outpost_squares::<COLOR>(attacks, pawns, OUTPOST_MASK[COLOR]);
    let own_pawns: BitBoard = attacks.pieces[COLOR][PieceType::PAWN];
    let enemy_pawns: BitBoard = attacks.pieces[COLOR ^ 1][PieceType::PAWN];
    let all_pawns: BitBoard = own_pawns | enemy_pawns;
    let blocked_center: i32 =
        (up::<COLOR>(own_pawns) & attacks.occupied & CENTER_FILES).count_bits() as i32;
    // Queens do not block a bishop's line of action
    let blockers: BitBoard = attacks.occupied
        ^ attacks.pieces[0][PieceType::QUEEN]
        ^ attacks.pieces[1][PieceType::QUEEN];

    for square in bishops {
        common::<COLOR, T>(
            eval,
            attacks,
            PieceType::BISHOP,
            square,
            get_bishop_attacks(square, blockers),
            &PARAMS.bishop_table,
            &PARAMS.bishop_mobility,
        );
        minor::<COLOR, T>(eval, attacks, square, 1);
        eval.add::<COLOR>(&PARAMS.closed_bishop[pawns.closedness as usize], 1);

        if outposts.get_square(square) {
            outpost::<COLOR, T>(eval, attacks, square, &PARAMS.bishop_outpost);
            eval.add::<COLOR>(&PARAMS.closed_outpost, pawns.closedness);
        }

        // Bad bishop: own pawns fixed on its color, worse behind a blocked center
        let color_complex: BitBoard = if BitBoard::LIGHT_SQUARES.get_square(square) {
            BitBoard::LIGHT_SQUARES
        } else {
            BitBoard::DARK_SQUARES
        };
        let same_color: i32 = (own_pawns & color_complex).count_bits() as i32;
        eval.add::<COLOR>(&PARAMS.bad_bishop, same_color * (1 + blocked_center));
        eval.add::<COLOR>(
            &PARAMS.bishop_xray_pawns,
            (enemy_pawns & get_bishop_rays(square)).count_bits() as i32,
        );
        if (get_bishop_attacks(square, all_pawns) & CENTER_SQUARES).count_bits() > 1 {
            eval.add::<COLOR>(&PARAMS.bishop_long_diagonal, 1);
        }
    }
}

fn rooks<const COLOR: usize, T: Trace>(
    eval: &mut Eval<T>,
    attacks: &mut Attacks,
    pawns: &PawnEntry,
) {
    let own_pawns: BitBoard = attacks.pieces[COLOR][PieceType::PAWN];
    let enemy_pawns: BitBoard = attacks.pieces[COLOR ^ 1][PieceType::PAWN];
    let queens: BitBoard =
        attacks.pieces[0][PieceType::QUEEN] | attacks.pieces[1][PieceType::QUEEN];
    let rooks: BitBoard = attacks.pieces[COLOR][PieceType::ROOK];
    let outposts: BitBoard = outpost_squares::<COLOR>(attacks, pawns, ROOK_OUTPOST_MASK[COLOR]);
    let king: Square = attacks.king[COLOR];
    let enemy_king: Square = attacks.king[COLOR ^ 1];
    // Own rooks and any queen do not block a rook's line of action
    let blockers: BitBoard = attacks.occupied ^ queens ^ rooks;

    for square in rooks {
        let mobility: usize = common::<COLOR, T>(
            eval,
            attacks,
            PieceType::ROOK,
            square,
            get_rook_attacks(square, blockers),
            &PARAMS.rook_table,
            &PARAMS.rook_mobility,
        );
        eval.add::<COLOR>(&PARAMS.closed_rook[pawns.closedness as usize], 1);

        let file: BitBoard = square.file().to_bitboard();
        if (own_pawns & file).is_empty() {
            let open: usize = (enemy_pawns & file).is_empty() as usize;
            eval.add::<COLOR>(&PARAMS.rook_open_file[open], 1);
        } else if mobility <= TRAPPED_ROOK_MOBILITY {
            // Boxed in on the same side as its king
            let king_file: usize = king.file().to_index();
            if (king_file < 4) == (square.file().to_index() < king_file) {
                eval.add::<COLOR>(&PARAMS.trapped_rook, 1);
            }
        }
        if !(queens & file).is_empty() {
            eval.add::<COLOR>(&PARAMS.rook_on_queen_file, 1);
        }

        if relative_rank::<COLOR>(square) == 6 && relative_rank::<COLOR>(enemy_king) >= 6 {
            eval.add::<COLOR>(&PARAMS.rook_on_seventh, 1);
        }

        if outposts.get_square(square) {
            outpost::<COLOR, T>(eval, attacks, square, &PARAMS.rook_outpost);
        }
    }
}

fn queens<const COLOR: usize, T: Trace>(eval: &mut Eval<T>, attacks: &mut Attacks) {
    for square in attacks.pieces[COLOR][PieceType::QUEEN] {
        let targets: BitBoard = get_rook_attacks(square, attacks.occupied)
            | get_bishop_attacks(square, attacks.occupied);
        common::<COLOR, T>(
            eval,
            attacks,
            PieceType::QUEEN,
            square,
            targets,
            &PARAMS.queen_table,
            &PARAMS.queen_mobility,
        );
    }
}
