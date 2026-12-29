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

// src/eval/mod.rs

//! Static board evaluation.

mod attacks;
mod king;
mod masks;
mod params;
mod passed;
mod pawns;
mod pieces;
mod scale;
mod space;
mod threats;
mod trace;
#[cfg(feature = "tune")]
pub mod tuner;
mod value;
mod weights;

pub use pawns::PawnTable;

use attacks::Attacks;
use king::{danger_penalty, king_danger};
use laura_core::{BitBoard, Board, Color, PieceType};
use passed::passed_pawns;
use pawns::PawnEntry;
use pieces::pieces;
use scale::{NON_PAWN_VALUE, SCALE_NORMAL, scale_factor};
use space::space;
use threats::threats;
use trace::{Eval, NoTrace, Trace};
use value::Value;
use weights::PARAMS;

const WHITE: usize = Color::White as usize;
const BLACK: usize = Color::Black as usize;

// Bonus for the side to move.
const TEMPO: i32 = 35;

// Game phase of a full middlegame.
const PHASE_MAX: i32 = 128;

// Static evaluation from the point of view of the side to move.
// pawn_key is the hash of both pawn bitboards.
pub fn evaluate(board: &Board, pawn_key: u64, pawn_table: &mut PawnTable) -> i32 {
    let mut attacks: Attacks = Attacks::new(board);
    let pawns: &PawnEntry = pawn_table.probe(
        pawn_key,
        [
            attacks.pieces[WHITE][PieceType::PAWN],
            attacks.pieces[BLACK][PieceType::PAWN],
        ],
        attacks.king,
    );

    let mut eval: Eval<NoTrace> = Eval::default();
    piece_terms(&mut eval, &mut attacks, pawns);

    let mut score: Value = eval.score + pawns.score + pawns.shelter;
    if board.pieces_bitboard[PieceType::QUEEN].is_empty() {
        score += pawns.queenless;
    }
    score -= danger_penalty(eval.danger[WHITE]);
    score += danger_penalty(eval.danger[BLACK]);

    // The endgame term is scaled by the winning chances of the side it favors
    let strong: usize = if score.eg() > 0 { WHITE } else { BLACK };
    let scale: i32 = scale_factor(&attacks, pawns, strong);
    let white: i32 = interpolate(score, phase(board), scale);

    let relative: i32 = if board.side == Color::White {
        white
    } else {
        -white
    };
    relative + TEMPO
}

// Every term that depends on the pieces.
#[inline(always)]
fn piece_terms<T: Trace>(eval: &mut Eval<T>, attacks: &mut Attacks, pawns: &PawnEntry) {
    // King placement
    for color in [WHITE, BLACK] {
        let index: usize = attacks.king[color].to_index() ^ (56 * (color ^ 1));
        if color == WHITE {
            eval.add::<WHITE>(&PARAMS.king_table[index], 1);
        } else {
            eval.add::<BLACK>(&PARAMS.king_table[index], 1);
        }
    }

    pieces::<WHITE, T>(eval, attacks, pawns);
    pieces::<BLACK, T>(eval, attacks, pawns);

    // From here on the attack maps are complete
    king_danger::<WHITE, T>(eval, attacks);
    king_danger::<BLACK, T>(eval, attacks);
    threats::<WHITE, T>(eval, attacks, pawns);
    threats::<BLACK, T>(eval, attacks, pawns);
    passed_pawns::<WHITE, T>(eval, attacks, pawns);
    passed_pawns::<BLACK, T>(eval, attacks, pawns);
    space::<WHITE, T>(eval, attacks, pawns);
    space::<BLACK, T>(eval, attacks, pawns);
}

// Blends both game stages by phase, with the endgame scaled down when it is drawish.
#[inline(always)]
fn interpolate(score: Value, phase: i32, scale: i32) -> i32 {
    let endgame: i32 = score.eg() * scale / SCALE_NORMAL;
    (score.mg() * phase + endgame * (PHASE_MAX - phase)) / PHASE_MAX
}

// Game phase in 0..=PHASE_MAX, from the non-pawn material on the board.
fn phase(board: &Board) -> i32 {
    const MG_LIMIT: i32 = 15258;
    const EG_LIMIT: i32 = 3915;

    let count = |piece: usize| -> i32 {
        let pieces: BitBoard = board.pieces_bitboard[piece];
        pieces.count_bits() as i32
    };
    let material: i32 = (PieceType::KNIGHT..=PieceType::QUEEN)
        .map(|piece| count(piece) * NON_PAWN_VALUE[piece])
        .sum();

    (material.clamp(EG_LIMIT, MG_LIMIT) - EG_LIMIT) * PHASE_MAX / (MG_LIMIT - EG_LIMIT)
}

#[cfg(test)]
mod test {
    use super::{Attacks, BLACK, PawnTable, TEMPO, WHITE, evaluate};
    use laura_core::{BitBoard, Board, MoveList, PieceType, legal_moves};
    use std::str::FromStr;

    pub const FENS: [&str; 12] = [
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        "r2r2k1/ppp2p1p/5qp1/3pnb2/1b1NpQ2/1PN1P3/P1PP1PPP/R3KB1R b KQ - 0 1",
        "r2r2k1/pp3pbp/3p2p1/3Np3/2P1P2q/P4P2/1P1Q2PP/1K1R3R w - - 2 21",
        "rnbqkbnr/p4p1p/2p1p1p1/1p1p4/1P6/P3PNP1/2PP1P1P/RNBQKB1R w KQkq - 0 1",
        "8/6k1/8/1P4p1/1P6/6P1/1K6/8 w - - 0 1",
        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
        "2r3k1/5pp1/p2p3p/1p1Pp3/1P2P3/P1R2P2/6PP/6K1 b - - 0 30",
        "r1bq1rk1/pp2bppp/2np1n2/4p3/4P3/1NN1B3/PPP1BPPP/R2Q1RK1 w - - 0 9",
        "4k3/pp3ppp/3p4/2p1p3/2P1P3/3P4/PP3PPP/4K3 b - - 0 1",
        "r4rk1/1bpq1ppp/p7/1p1P1N2/4R1Q1/1B6/PP3PPP/3R2K1 w - - 0 20",
        "8/3b1k2/3P4/2P3p1/3B4/6K1/8/8 b - - 0 50",
    ];

    fn eval(board: &Board, table: &mut PawnTable) -> i32 {
        let mut position: crate::Position = crate::Position::default();
        position.set_board(*board);
        evaluate(board, position.pawn_key(), table)
    }

    // Mirrors a FEN vertically and swaps colors: the same game seen from the other side.
    fn mirror(fen: &str) -> String {
        let swap_case = |text: &str| -> String {
            text.chars()
                .map(|c| {
                    if c.is_ascii_uppercase() {
                        c.to_ascii_lowercase()
                    } else {
                        c.to_ascii_uppercase()
                    }
                })
                .collect()
        };

        let fields: Vec<&str> = fen.split(' ').collect();
        let ranks: Vec<String> = fields[0].split('/').rev().map(swap_case).collect();
        let side: &str = if fields[1] == "w" { "b" } else { "w" };
        format!("{} {side} - - 0 1", ranks.join("/"))
    }

    // Plays random games from every test position, preferring captures so that
    // endgames are reached, and calls `check` on each position.
    fn random_positions(mut check: impl FnMut(&Board)) {
        let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
        for fen in FENS.iter().cycle().take(240) {
            let mut board: Board = Board::from_str(fen).unwrap();
            for _ in 0..200 {
                check(&board);
                let moves: MoveList = legal_moves!(&board);
                if moves.is_empty() {
                    break;
                }
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let captures: Vec<_> = moves.iter().filter(|mv| mv.is_capture()).collect();
                let pick: usize = (seed >> 8) as usize;
                board = if !captures.is_empty() && seed % 3 == 0 {
                    board.make_move(*captures[pick % captures.len()])
                } else {
                    board.make_move(moves[pick % moves.len()])
                };
            }
        }
    }

    #[test]
    fn starting_position_is_balanced() {
        let board: Board = Board::default();
        assert_eq!(eval(&board, &mut PawnTable::default()), TEMPO);
    }

    #[test]
    fn color_symmetry() {
        let mut table: PawnTable = PawnTable::default();
        random_positions(|board| {
            let fen: String = board.to_fen().to_string();
            let mirrored: Board = Board::from_str(&mirror(&fen)).unwrap();
            assert_eq!(
                eval(board, &mut table),
                eval(&mirrored, &mut table),
                "{fen}"
            );
        });
    }

    // A cached pawn entry must give the same result as a fresh computation.
    #[test]
    fn pawn_table_is_transparent() {
        let mut shared: PawnTable = PawnTable::default();
        let mut fresh: PawnTable = PawnTable::default();
        random_positions(|board| {
            // Key 0 makes every structure compete for one slot of the second table
            let expected: i32 = evaluate(board, 0, &mut fresh);
            assert_eq!(eval(board, &mut shared), expected);
        });
    }

    #[test]
    fn closedness_of_known_structures() {
        let mut table: PawnTable = PawnTable::default();
        let mut closedness = |fen: &str| -> i32 {
            let board: Board = Board::from_str(fen).unwrap();
            let attacks: Attacks = Attacks::new(&board);
            let pawns: [BitBoard; 2] = [
                attacks.pieces[WHITE][PieceType::PAWN],
                attacks.pieces[BLACK][PieceType::PAWN],
            ];
            table.probe(0, pawns, attacks.king).closedness
        };

        assert_eq!(closedness(FENS[0]), 5);
        // Locked King's Indian center
        assert_eq!(
            closedness("r1bq1rk1/pp2npbp/3p1np1/2pPp3/2P1P3/2N2N2/PP2BPPP/R1BQ1RK1 w - - 0 10"),
            8
        );
        // Open position with a few pawns left
        assert_eq!(
            closedness("r2r2k1/pp3ppp/8/8/8/8/PP3PPP/R2R2K1 w - - 0 20"),
            0
        );
    }

    #[test]
    fn pins_restrict_attacks() {
        // The knight on e4 is pinned to e1; the bishop on c3 can only move along its pin
        let board: Board = Board::from_str("4r1k1/8/8/8/1b2N3/2B5/8/4K3 w - - 0 1").unwrap();
        let attacks: Attacks = Attacks::new(&board);
        let knight = laura_core::Square::E4;
        let bishop = laura_core::Square::C3;
        assert_eq!(attacks.blockers[WHITE].count_bits(), 2);
        assert!(
            attacks
                .restrict_to_pin(WHITE, knight, laura_core::get_knight_attacks(knight))
                .is_empty()
        );
        let moves: BitBoard = attacks.restrict_to_pin(
            WHITE,
            bishop,
            laura_core::get_bishop_attacks(bishop, attacks.occupied),
        );
        assert_eq!(moves.count_bits(), 2);
    }
}
