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

// src/evaluation.rs

//! Static board evaluation.

use laura_core::{
    BitBoard, Board, Color, Piece, PieceType, Square, get_bishop_attacks, get_knight_attacks,
    get_rook_attacks,
};
use std::ops::{AddAssign, Mul, Sub};

const WHITE: usize = Color::White as usize;
const BLACK: usize = Color::Black as usize;

#[derive(Debug, Clone, Copy)]
pub struct Value(pub i32, pub i32);

impl AddAssign for Value {
    fn add_assign(&mut self, rhs: Self) {
        self.0 += rhs.0;
        self.1 += rhs.1;
    }
}

impl Sub for Value {
    type Output = Value;

    fn sub(self, rhs: Self) -> Self::Output {
        Value(self.0 - rhs.0, self.1 - rhs.1)
    }
}

impl Mul for Value {
    type Output = Value;

    fn mul(self, rhs: Self) -> Self::Output {
        Value(self.0 * rhs.0, self.1 * rhs.1)
    }
}

pub const PIECE_VALUE: [Value; 6] = [
    Value(123, 71),     // Pawns
    Value(465, 315),    // Knights
    Value(535, 358),    // Bishops
    Value(690, 553),    // Rooks
    Value(1480, 1084),  // Queens
    Value(0, 0),        // Kings
];

#[rustfmt::skip]
pub const PAWN_TABLE: [Value; 64] = [
    Value(0, 0),    Value(0, 0),    Value(0, 0),    Value(0, 0),    Value(0, 0),    Value(0, 0),    Value(0, 0),    Value(0, 0),
    Value(54, 140), Value(37, 138), Value(20, 118), Value(22, 88),  Value(98, 73),  Value(136, 92), Value(19, 128), Value(-39, 124),
    Value(9, 84),   Value(-2, 74),  Value(54, 59),  Value(28, 24),  Value(60, 19),  Value(133, 34), Value(27, 51),  Value(12, 59),
    Value(20, 17),  Value(9, 6),    Value(13, -4),  Value(14, -23), Value(27, -21), Value(42, -15), Value(23, -4),  Value(7, -4),
    Value(-14, 13), Value(-19, 8),  Value(4, -3),   Value(9, -10),  Value(4, -7),   Value(34, -6),  Value(13, -2),  Value(-6, -3),
    Value(-20, 15), Value(-41, 14), Value(-2, 12),  Value(-7, 11),  Value(4, 16),   Value(12, 12),  Value(16, 7),   Value(4, 1),
    Value(-16, 34), Value(-9, 34),  Value(-9, 35),  Value(1, 27),   Value(1, 35),   Value(48, 34),  Value(50, 29),  Value(1, 12),
    Value(0, 0),    Value(0, 0),    Value(0, 0),    Value(0, 0),    Value(0, 0),    Value(0, 0),    Value(0, 0),    Value(0, 0),
];

#[rustfmt::skip]
pub const KNIGHT_TABLE: [Value; 64] = [
    Value(-284, -49),Value(-114, -43),Value(-59, -13),Value(-118, -1),Value(42, -10), Value(-153, -32),Value(-208, -29),Value(-143, -99),
    Value(-60, -24),Value(-7, 2),   Value(131, 0),  Value(63, 15),  Value(148, 3),  Value(129, 2),  Value(23, -14), Value(41, -37),
    Value(20, -17), Value(56, 8),   Value(76, 41),  Value(114, 40), Value(171, 24), Value(206, 31), Value(110, 7),  Value(48, -6),
    Value(61, 5),   Value(64, 30),  Value(52, 40),  Value(105, 55), Value(63, 49),  Value(94, 47),  Value(49, 30),  Value(88, 1),
    Value(35, -2),  Value(49, 16),  Value(67, 41),  Value(57, 44),  Value(80, 48),  Value(71, 27),  Value(55, 13),  Value(24, 2),
    Value(14, -15), Value(43, 12),  Value(62, 21),  Value(73, 39),  Value(85, 40),  Value(62, 27),  Value(76, 5),   Value(25, -24),
    Value(30, -22), Value(18, -9),  Value(45, 4),   Value(66, 11),  Value(65, 9),   Value(63, 10),  Value(60, -6),  Value(47, -19),
    Value(-12, -53),Value(29, -17), Value(8, -4),   Value(39, 6),   Value(32, -3),  Value(41, 4),   Value(26, -22), Value(-26, -28),
];

#[rustfmt::skip]
pub const BISHOP_TABLE: [Value; 64] = [
    Value(-25, 12), Value(-68, 1),  Value(-47, 9),  Value(-129, 15),Value(-207, 16),Value(-36, 10), Value(-68, 14), Value(-73, 25),
    Value(-34, 10), Value(20, 14),  Value(-18, 12), Value(-9, 4),   Value(19, 14),  Value(82, 10),  Value(3, 17),   Value(53, -3),
    Value(-5, 24),  Value(7, 18),   Value(77, 18),  Value(10, 23),  Value(81, 18),  Value(60, 33),  Value(70, 22),  Value(58, 21),
    Value(-7, 23),  Value(15, 22),  Value(13, 20),  Value(31, 32),  Value(26, 29),  Value(-6, 17),  Value(29, 12),  Value(23, 17),
    Value(25, 17),  Value(17, 12),  Value(21, 23),  Value(42, 19),  Value(44, 23),  Value(13, 18),  Value(26, 9),   Value(11, 13),
    Value(52, 11),  Value(47, 20),  Value(41, 19),  Value(17, 25),  Value(28, 23),  Value(46, 17),  Value(32, 6),   Value(50, 11),
    Value(30, 18),  Value(56, 8),   Value(36, 6),   Value(30, 12),  Value(33, 18),  Value(50, 14),  Value(83, 13),  Value(38, 5),
    Value(55, 7),   Value(29, 17),  Value(30, 14),  Value(38, 20),  Value(23, 21),  Value(12, 24),  Value(46, 5),   Value(59, 7),
];

#[rustfmt::skip]
pub const ROOK_TABLE: [Value; 64] = [
    Value(84, 41),  Value(117, 36), Value(123, 35), Value(124, 33), Value(213, 30), Value(255, 31), Value(154, 38), Value(100, 34),
    Value(65, 19),  Value(49, 30),  Value(88, 29),  Value(124, 24), Value(75, 23),  Value(155, 32), Value(193, 27), Value(139, 24),
    Value(45, 36),  Value(22, 36),  Value(16, 34),  Value(43, 33),  Value(76, 32),  Value(115, 34), Value(174, 35), Value(111, 31),
    Value(11, 30),  Value(19, 28),  Value(33, 34),  Value(54, 30),  Value(21, 28),  Value(57, 31),  Value(95, 30),  Value(80, 27),
    Value(15, 25),  Value(-3, 27),  Value(-4, 28),  Value(15, 31),  Value(24, 29),  Value(31, 22),  Value(71, 22),  Value(49, 17),
    Value(9, 17),   Value(16, 18),  Value(26, 19),  Value(45, 20),  Value(40, 21),  Value(46, 16),  Value(81, 8),   Value(52, 9),
    Value(17, 19),  Value(20, 20),  Value(18, 28),  Value(36, 22),  Value(42, 20),  Value(52, 19),  Value(82, 17),  Value(-9, 16),
    Value(36, 24),  Value(40, 23),  Value(49, 24),  Value(56, 27),  Value(65, 19),  Value(63, 23),  Value(32, 13),  Value(57, -7),
];

#[rustfmt::skip]
pub const QUEEN_TABLE: [Value; 64] = [
    Value(50, 60),  Value(64, 71),  Value(135, 67), Value(146, 85), Value(216, 70), Value(188, 81), Value(117, 60), Value(77, 89),
    Value(29, 78),  Value(23, 72),  Value(25, 85),  Value(-8, 118), Value(15, 104), Value(180, 133),Value(92, 119), Value(233, 47),
    Value(38, 51),  Value(41, 62),  Value(85, 81),  Value(83, 82),  Value(119, 126),Value(147, 99), Value(222, 77), Value(155, 85),
    Value(36, 63),  Value(52, 75),  Value(45, 74),  Value(47, 104), Value(51, 121), Value(61, 125), Value(55, 108), Value(96, 96),
    Value(52, 62),  Value(53, 73),  Value(55, 71),  Value(44, 105), Value(67, 97),  Value(70, 79),  Value(74, 87),  Value(63, 86),
    Value(62, 32),  Value(73, 28),  Value(64, 73),  Value(68, 60),  Value(66, 70),  Value(73, 73),  Value(86, 80),  Value(77, 58),
    Value(75, 60),  Value(82, 55),  Value(83, 45),  Value(92, 45),  Value(96, 42),  Value(103, 29), Value(108, 28), Value(85, 60),
    Value(92, 44),  Value(83, 40),  Value(86, 38),  Value(93, 33),  Value(84, 49),  Value(70, 36),  Value(55, 34),  Value(124, 16),
];

#[rustfmt::skip]
pub const KING_TABLE: [Value; 64] = [
    Value(566, -83),Value(104, -28),Value(293, -32),Value(201, -18),Value(329, -21),Value(284, -9), Value(124, -15),Value(276, -50),
    Value(104, -31),Value(272, 0),  Value(248, -5), Value(180, -1), Value(254, 0),  Value(266, 21), Value(-172, 24),Value(-66, 1),
    Value(177, -25),Value(269, 9),  Value(143, 9),  Value(113, 10), Value(-133, 18),Value(-20, 33), Value(45, 38),  Value(15, 8),
    Value(-120, -28),Value(-80, 0),  Value(7, 13),   Value(-79, 19), Value(-149, 20),Value(-187, 29),Value(-80, 22), Value(-107, 3),
    Value(-93, -36),Value(19, -7),  Value(-86, 14), Value(-178, 21),Value(-157, 26),Value(-268, 25),Value(-136, 12),Value(-207, -6),
    Value(17, -31), Value(39, -5),  Value(-105, 13),Value(-124, 21),Value(-133, 24),Value(-67, 21), Value(5, 8),    Value(-5, -9),
    Value(20, -26), Value(-59, -3), Value(-80, 11), Value(-129, 18),Value(-109, 19),Value(-84, 18), Value(-22, 9),  Value(-32, -11),
    Value(-104, -39),Value(-20, -17),Value(-43, -6), Value(-123, -12),Value(-42, -20),Value(-95, -6), Value(-6, -21), Value(-15, -51),
];

pub const PASSED_PAWN_BONUS: [Value; 8] = [
    Value(0, 0),    // Rank 1
    Value(13, -8),  // Rank 2
    Value(16, 3),   // Rank 3
    Value(10, 22),  // Rank 4
    Value(16, 67),  // Rank 5
    Value(12, 108), // Rank 6
    Value(47, 133), // Rank 7
    Value(0, 0),    // Rank 8
];
pub const PASSED_PAWN_ENDGAME_BONUS: [Value; 8] = [
    Value(0, 0),        // Rank 1
    Value(-14, 10),     // Rank 2
    Value(-34, 7),      // Rank 3
    Value(-54, 7),      // Rank 4
    Value(-53, -9),     // Rank 5
    Value(-145, 20),    // Rank 6
    Value(-100, 32),    // Rank 7
    Value(0, 0),        // Rank 8
];
pub const ISOLATED_PAWN: Value = Value(-15, -4);
pub const DOUBLED_PAWN_PENALTY: [Value; 8] = [
    Value(-7, -14), // File A
    Value(11, -8),  // File B
    Value(-5, -14), // File C
    Value(1, -14),  // File D
    Value(1, -10),  // File E
    Value(-6, -7),  // File F
    Value(-5, -5),  // File G
    Value(-2, -12), // File H
];
pub const CONNECTED_PAWN_BONUS: [Value; 8] = [
    Value(0, 0),    // Rank One
    Value(8, -2),   // Rank Two
    Value(27, 10),  // Rank Three
    Value(25, 13),  // Rank Four
    Value(24, 23),  // Rank Five
    Value(27, 31),  // Rank Six
    Value(150, 8),  // Rank Seven
    Value(0, 0),    // Rank Eight
];
pub const DOUBLE_SUPPORTED_PAWN_BONUS: [Value; 8] = [
    Value(0, 0),
    Value(5, 10),
    Value(20, 12),
    Value(12, -2),
    Value(32, -2),
    Value(35, 35),
    Value(40, 40),
    Value(0, 0),
];
pub const PAWN_ADVANCE_ENDGAME_BONUS: [Value; 8] = [
    Value(0, 0),
    Value(40, 8),
    Value(41, 18),
    Value(33, 30),
    Value(29, 41),
    Value(51, -8),
    Value(-100, -28),
    Value(0, 0),
];
pub const CENTRAL_PAWN_BONUS: Value = Value(19, 2);
pub const OUTPOST_KNIGHT_BONUS: [Value; 8] = [
    Value(0, 0),    // Rank One
    Value(0, 0),    // Rank Two
    Value(0, 0),    // Rank Three
    Value(10, 18),  // Rank Four
    Value(9, 25),   // Rank Five
    Value(2, 40),   // Rank Six
    Value(-30, -5), // Rank Seven
    Value(0, 0),    // Rank Eight
];
pub const KNIGHT_MOBILITY_BONUS: [Value; 9] = [
    Value(23, -19), // 0
    Value(50, 29),  // 1
    Value(62, 32),  // 2
    Value(69, 30),  // 3
    Value(79, 29),  // 4
    Value(80, 31),  // 5
    Value(82, 29),  // 6
    Value(83, 26),  // 7
    Value(83, 19),  // 8
];
pub const BISHOP_PAIR: Value = Value(35, 64);
pub const OUTPOST_BISHOP_BONUS: [Value; 8] = [
    Value(0, 0),    // Rank One
    Value(0, 0),    // Rank Two
    Value(0, 0),    // Rank Three
    Value(-1, 7),   // Rank Four
    Value(27, -3),  // Rank Five
    Value(43, -5),  // Rank Six
    Value(89, 8),   // Rank Seven
    Value(0, 0),    // Rank Eight
];
pub const BISHOP_MOBILITY_BONUS: [Value; 14] = [
    Value(-60, -80),    // 0
    Value(-30, -50),    // 1
    Value(1, -60),      // 2
    Value(20, -42),     // 3
    Value(31, -32),     // 4
    Value(40, -20),     // 5
    Value(49, -9),      // 6
    Value(58, 0),       // 7
    Value(69, 7),       // 8
    Value(69, 11),      // 9
    Value(81, 16),      // 10
    Value(92, 9),       // 11
    Value(90, 15),      // 12
    Value(123, 5),      // 13
];
pub const OPEN_FILE_ROOK: [Value; 2] = [Value(21, 17), Value(51, 6)];
pub const ROOK_ON_SEVENTH: Value = Value(-52, 33);
pub const ROOK_MOBILITY_BONUS: [Value; 15] = [
    Value(-30, -60),    // 0
    Value(-20, -40),    // 1
    Value(32, -2),      // 2
    Value(47, 10),      // 3
    Value(50, 24),      // 4
    Value(56, 30),      // 5
    Value(58, 41),      // 6
    Value(63, 45),      // 7
    Value(71, 46),      // 8
    Value(70, 52),      // 9
    Value(78, 55),      // 10
    Value(81, 58),      // 11
    Value(81, 64),      // 12
    Value(95, 72),      // 13
    Value(102, 65),     // 14
];
pub const OUTPOST_ROOK_BONUS: [Value; 8] = [
    Value(0, 0),        // Rank One
    Value(0, 0),        // Rank Two
    Value(0, 0),        // Rank Three
    Value(-25, -15),    // Rank Four
    Value(7, -5),       // Rank Five
    Value(4, 5),        // Rank Six
    Value(-8, 27),      // Rank Seven
    Value(0, 0),        // Rank Eight
];
pub const QUEEN_MOBILITY_BONUS: [Value; 28] = [
    Value(-60, -80),    // 0
    Value(-50, -70),
    Value(-40, -60),
    Value(-35, -50),
    Value(-30, -40),
    Value(137, -80),
    Value(139, -150),
    Value(141, -54),
    Value(139, -15),
    Value(147, 4),
    Value(148, 3),      // 10
    Value(147, 22),
    Value(152, 38),
    Value(157, 44),
    Value(163, 53),
    Value(170, 53),
    Value(173, 62),
    Value(171, 71),
    Value(174, 80),
    Value(177, 84),
    Value(181, 83),     // 20
    Value(180, 89),
    Value(178, 97),
    Value(191, 84),
    Value(202, 81),
    Value(234, 73),
    Value(171, 78),
    Value(512, 29),     // 27
];
pub const OPEN_FILE_KING: [Value; 2] = [Value(-26, -15), Value(-74, -16)];
pub const SHIELD_PENALTY: [Value; 4] = [Value(-5, -18), Value(13, 14), Value(23, 25), Value(34, 7)];
pub const PAWN_STORM: [Value; 8] = [
    Value(-41, 187),
    Value(41, 103),
    Value(31, -9),
    Value(42, -6),
    Value(46, 7),
    Value(49, -8),
    Value(48, -1),
    Value(38, 1),
];
pub const TEMPO: i32 = 35;

pub fn evaluate(board: &Board) -> i32 {
    let eval: Value = evaluate_pieces(board);

    // Game phase calculation from Stockfish
    let phase: i32 = phase(board);

    // Interpolated evaluation from White perspective
    let mut eval: i32 = (eval.0 * phase + (eval.1 * (128 - phase))) / 128;

    // Convert to side-to-move perspective
    if board.side == Color::Black {
        eval = -eval;
    }

    // Tempo bonus always favors the side to move
    eval + TEMPO
}

fn evaluate_pieces(board: &Board) -> Value {
    let mut eval: Value = Value(0, 0);
    eval += evaluate_pawns::<WHITE>(board) - evaluate_pawns::<BLACK>(board);
    eval += evaluate_king_pawns::<WHITE>(board) - evaluate_king_pawns::<BLACK>(board);
    eval += evaluate_knights::<WHITE>(board) - evaluate_knights::<BLACK>(board);
    eval += evaluate_bishops::<WHITE>(board) - evaluate_bishops::<BLACK>(board);
    eval += evaluate_rooks::<WHITE>(board) - evaluate_rooks::<BLACK>(board);
    eval += evaluate_queens::<WHITE>(board) - evaluate_queens::<BLACK>(board);
    eval += evaluate_kings::<WHITE>(board) - evaluate_kings::<BLACK>(board);

    eval
}

fn evaluate_pawns<const COLOR: usize>(board: &Board) -> Value {
    let mut eval: Value = Value(0, 0);
    let pawns: BitBoard = board.pieces_bitboard[PieceType::PAWN] & board.sides_bitboard[COLOR];
    let enemy_pawns: BitBoard =
        board.pieces_bitboard[PieceType::PAWN] & board.sides_bitboard[COLOR ^ 1];
    let connected: BitBoard = connected_pawns::<COLOR>(pawns);

    // Detect endgame: no queens, and at most one minor piece or one rook per side
    let queens: u32 = board.pieces_bitboard[PieceType::QUEEN].count_bits();
    let is_endgame = queens == 0;

    for square in pawns {
        eval += PIECE_VALUE[PieceType::PAWN];
        eval += PAWN_TABLE[square.to_index() ^ (56 * (COLOR ^ 1))];

        let rank_index = square.rank().to_index() ^ (7 * COLOR);

        // Passed pawn bonus
        if enemy_pawns.0 & PASSED_PAWN_MASKS[COLOR][square.to_index()] == 0 {
            eval += PASSED_PAWN_BONUS[rank_index];
            // Extra endgame incentive for passed pawns when no queen
            if is_endgame {
                eval += PASSED_PAWN_ENDGAME_BONUS[rank_index];
            }
        }
        // Isolated pawn penalties
        if pawns.0 & ISOLATED_PAWN_MASKS[square.file().to_index()] == 0 {
            eval += ISOLATED_PAWN;
        }
        // Penalty for doubled pawns
        if pawns.0 & DOUBLED_PAWN_MASK[square.to_index()] != 0 {
            eval += DOUBLED_PAWN_PENALTY[square.file().to_index()];
        }

        //Double supported pawn bonus
        if (pawns.0 & DOUBLE_SUPPORTED_PAWN_MASKS[COLOR][square.to_index()]).count_ones() >= 2 {
            eval += DOUBLE_SUPPORTED_PAWN_BONUS[rank_index]
        }

        // Central pawn bonus
        if CENTER_MASK & (1u64 << square.to_index()) != 0 {
            eval += CENTRAL_PAWN_BONUS;
        }

        // Endgame: general advancement bonus for all pawns (rank-scaled)
        // Encourages flank pawns (a,b,c,f,g,h) to push forward in endgame
        if is_endgame {
            eval += PAWN_ADVANCE_ENDGAME_BONUS[rank_index];
        }
    }

    // Connected pawn bonus
    for square in connected {
        eval += CONNECTED_PAWN_BONUS[square.rank().to_index() ^ (7 * COLOR)]
    }

    eval
}

fn connected_pawns<const COLOR: usize>(pawns: BitBoard) -> BitBoard {
    let phalanx: BitBoard = pawns.left_for::<COLOR>() | pawns.right_for::<COLOR>();
    let supported: BitBoard = pawns.up_left_for::<COLOR>() | pawns.up_right_for::<COLOR>();
    pawns & (phalanx | supported)
}

fn evaluate_king_pawns<const COLOR: usize>(board: &Board) -> Value {
    let mut eval: Value = Value(0, 0);
    let pawns: BitBoard = board.pieces_bitboard[PieceType::PAWN] & board.sides_bitboard[COLOR];
    let enemy_pawns: BitBoard =
        board.pieces_bitboard[PieceType::PAWN] & board.sides_bitboard[COLOR ^ 1];
    let king: Square = (board.pieces_bitboard[PieceType::KING] & board.sides_bitboard[COLOR])
        .to_square()
        .unwrap();

    // King safety (shelter, open files, pawn storm) only applies in middlegame.
    // In endgame (no queens) the king should be active, so we skip these penalties.
    let queens: u32 = board.pieces_bitboard[PieceType::QUEEN].count_bits();
    let is_endgame: bool = queens == 0;

    if !is_endgame && king.rank().to_index() ^ (7 * COLOR) <= 1 {
        // Open/Semi-open file penalty
        if pawns & king.file().to_bitboard() == BitBoard::EMPTY {
            let open: usize = (enemy_pawns & king.file().to_bitboard() == BitBoard::EMPTY) as usize;
            eval += OPEN_FILE_KING[open];
        }

        // King Shelter
        let shield_mask: BitBoard = BitBoard(KING_SHELTER_MASK[COLOR][king.to_index()]);
        let shield_count: usize = (pawns & shield_mask).count_bits() as usize;
        eval += SHIELD_PENALTY[shield_count];

        // Pawn Storm
        for pawn in shield_mask {
            let enemy_pawn: BitBoard = pawn.file().to_bitboard() & enemy_pawns;
            let distance: usize = if let Some(square) = enemy_pawn.to_square_nearest::<COLOR>() {
                king.rank().to_index().abs_diff(square.rank().to_index())
            } else {
                7
            };

            eval += PAWN_STORM[distance];
        }
    }

    eval
}
fn evaluate_knights<const COLOR: usize>(board: &Board) -> Value {
    let mut eval: Value = Value(0, 0);
    let knights: BitBoard = board.pieces_bitboard[PieceType::KNIGHT] & board.sides_bitboard[COLOR];
    let enemy_pawns: BitBoard =
        board.pieces_bitboard[PieceType::PAWN] & board.sides_bitboard[COLOR ^ 1];
    let pawns: BitBoard = board.pieces_bitboard[PieceType::PAWN] & board.sides_bitboard[COLOR];
    let outpost: BitBoard = knights & OUTPOST_MASK[COLOR];

    for square in knights {
        eval += PIECE_VALUE[PieceType::KNIGHT];
        eval += KNIGHT_TABLE[square.to_index() ^ (56 * (COLOR ^ 1))];

        // Knight mobility bonus/penalty
        let mobility_count: usize =
            (get_knight_attacks(square) & !board.sides_bitboard[COLOR]).count_bits() as usize;
        eval += KNIGHT_MOBILITY_BONUS[mobility_count];
    }

    // Knight Outpost Bonus
    for square in outpost {
        if enemy_pawns.0 & DOUBLE_SUPPORTED_PAWN_MASKS[COLOR ^ 1][square.to_index()] == 0 {
            let count: u32 =
                (pawns.0 & DOUBLE_SUPPORTED_PAWN_MASKS[COLOR][square.to_index()]).count_ones();

            // Extra bonus if the knight it's supported by two pawns
            eval += OUTPOST_KNIGHT_BONUS[square.rank().to_index() ^ (7 * COLOR)]
                * Value(count as i32, count as i32);
        }
    }

    eval
}

fn evaluate_bishops<const COLOR: usize>(board: &Board) -> Value {
    let mut eval: Value = Value(0, 0);
    let bishops: BitBoard = board.pieces_bitboard[PieceType::BISHOP] & board.sides_bitboard[COLOR];
    let enemy_pawns: BitBoard =
        board.pieces_bitboard[PieceType::PAWN] & board.sides_bitboard[COLOR ^ 1];
    let pawns: BitBoard = board.pieces_bitboard[PieceType::PAWN] & board.sides_bitboard[COLOR];
    let outpost: BitBoard = bishops & OUTPOST_MASK[COLOR];

    // Bishop Pair Bonus
    if (bishops & BitBoard::LIGHT_SQUARES).count_bits() == 1
        && (bishops & BitBoard::DARK_SQUARES).count_bits() == 1
    {
        eval += BISHOP_PAIR;
    }

    let blockers: BitBoard = board.sides_bitboard[COLOR] | board.sides_bitboard[COLOR ^ 1];

    for square in bishops {
        eval += PIECE_VALUE[PieceType::BISHOP];
        eval += BISHOP_TABLE[square.to_index() ^ (56 * (COLOR ^ 1))];

        // Bishop mobility bonus/penalty
        let mobility_count: usize = get_bishop_attacks(square, blockers).count_bits() as usize;
        eval += BISHOP_MOBILITY_BONUS[mobility_count];
    }

    // Bishop Outpost Bonus
    for square in outpost {
        if enemy_pawns.0 & DOUBLE_SUPPORTED_PAWN_MASKS[COLOR ^ 1][square.to_index()] == 0 {
            let count: u32 =
                (pawns.0 & DOUBLE_SUPPORTED_PAWN_MASKS[COLOR][square.to_index()]).count_ones();

            // Extra bonus if the bishop it's supported by two pawns
            eval += OUTPOST_BISHOP_BONUS[square.rank().to_index() ^ (7 * COLOR)]
                * Value(count as i32, count as i32);
        }
    }

    eval
}

fn evaluate_rooks<const COLOR: usize>(board: &Board) -> Value {
    let mut eval: Value = Value(0, 0);
    let rooks: BitBoard = board.pieces_bitboard[PieceType::ROOK] & board.sides_bitboard[COLOR];
    let pawns: BitBoard = board.pieces_bitboard[PieceType::PAWN] & board.sides_bitboard[COLOR];
    let enemy_pawns: BitBoard =
        board.pieces_bitboard[PieceType::PAWN] & board.sides_bitboard[COLOR ^ 1];
    let enemy_king: Square = (board.pieces_bitboard[PieceType::KING]
        & board.sides_bitboard[COLOR ^ 1])
        .to_square()
        .unwrap();
    let outpost: BitBoard = rooks & ROOK_OUTPOST_MASK[COLOR];

    let blockers: BitBoard = board.sides_bitboard[COLOR] | board.sides_bitboard[COLOR ^ 1];

    for square in rooks {
        eval += PIECE_VALUE[PieceType::ROOK];
        eval += ROOK_TABLE[square.to_index() ^ (56 * (COLOR ^ 1))];

        // Open/Semi-open file bonus
        if pawns & square.file().to_bitboard() == BitBoard::EMPTY {
            let open: usize =
                (enemy_pawns & square.file().to_bitboard() == BitBoard::EMPTY) as usize;
            eval += OPEN_FILE_ROOK[open];
        }

        // 7 rank bonus
        if square.rank().to_index() ^ (7 * COLOR) == 6
            && enemy_king.rank().to_index() ^ (7 * COLOR) >= 6
        {
            eval += ROOK_ON_SEVENTH;
        }

        // Rook mobility bonus/penalty
        let mobility_count: usize = get_rook_attacks(square, blockers).count_bits() as usize;
        eval += ROOK_MOBILITY_BONUS[mobility_count];
    }

    // Rook Outpost Bonus
    for square in outpost {
        if enemy_pawns.0 & DOUBLE_SUPPORTED_PAWN_MASKS[COLOR ^ 1][square.to_index()] == 0 {
            let count: u32 =
                (pawns.0 & DOUBLE_SUPPORTED_PAWN_MASKS[COLOR][square.to_index()]).count_ones();

            // Extra bonus if the rook it's supported by two pawns
            eval += OUTPOST_ROOK_BONUS[square.rank().to_index() ^ (7 * COLOR)]
                * Value(count as i32, count as i32);
        }
    }

    eval
}

fn evaluate_queens<const COLOR: usize>(board: &Board) -> Value {
    let mut eval: Value = Value(0, 0);
    let queens: BitBoard = board.pieces_bitboard[PieceType::QUEEN] & board.sides_bitboard[COLOR];

    let blockers: BitBoard = board.sides_bitboard[COLOR] | board.sides_bitboard[COLOR ^ 1];

    for square in queens {
        eval += PIECE_VALUE[PieceType::QUEEN];
        eval += QUEEN_TABLE[square.to_index() ^ (56 * (COLOR ^ 1))];

        // Queen mobility bonus/penalty
        let mobility_count: usize = (get_rook_attacks(square, blockers)
            | get_bishop_attacks(square, blockers))
        .count_bits() as usize;
        eval += QUEEN_MOBILITY_BONUS[mobility_count];
    }

    eval
}

fn evaluate_kings<const COLOR: usize>(board: &Board) -> Value {
    let mut eval: Value = Value(0, 0);
    let king: Square = (board.pieces_bitboard[PieceType::KING] & board.sides_bitboard[COLOR])
        .to_square()
        .unwrap();

    eval += KING_TABLE[king.to_index() ^ (56 * (COLOR ^ 1))];

    eval
}

fn non_pawn_material(piece: Piece) -> i32 {
    match piece.piece_type() {
        PieceType::Pawn => 0,
        PieceType::Knight => 781,
        PieceType::Bishop => 825,
        PieceType::Rook => 1276,
        PieceType::Queen => 2538,
        PieceType::King => 0,
    }
}

pub fn phase(board: &Board) -> i32 {
    const MG_LIMIT: i32 = 15258;
    const EG_LIMIT: i32 = 3915;

    let mut npm: i32 = board.pieces_bitboard[PieceType::KNIGHT].count_bits() as i32 * 781
        + board.pieces_bitboard[PieceType::BISHOP].count_bits() as i32 * 825
        + board.pieces_bitboard[PieceType::ROOK].count_bits() as i32 * 1276
        + board.pieces_bitboard[PieceType::QUEEN].count_bits() as i32 * 2538;

    npm = EG_LIMIT.max(MG_LIMIT.min(npm));

    ((npm - EG_LIMIT) * 128) / (MG_LIMIT - EG_LIMIT)
}

#[rustfmt::skip]
pub const PASSED_PAWN_MASKS: [[u64; 64]; 2] = [
    [
        217020518514230016, 506381209866536704, 1012762419733073408, 2025524839466146816, 4051049678932293632, 8102099357864587264, 16204198715729174528, 13889313184910721024,
        217020518514229248, 506381209866534912, 1012762419733069824, 2025524839466139648, 4051049678932279296, 8102099357864558592, 16204198715729117184, 13889313184910671872,
        217020518514032640, 506381209866076160, 1012762419732152320, 2025524839464304640, 4051049678928609280, 8102099357857218560, 16204198715714437120, 13889313184898088960,
        217020518463700992, 506381209748635648, 1012762419497271296, 2025524838994542592, 4051049677989085184, 8102099355978170368, 16204198711956340736, 13889313181676863488,
        217020505578799104, 506381179683864576, 1012762359367729152, 2025524718735458304, 4051049437470916608, 8102098874941833216, 16204197749883666432, 13889312357043142656,
        217017207043915776, 506373483102470144, 1012746966204940288, 2025493932409880576, 4050987864819761152, 8101975729639522304, 16203951459279044608, 13889101250810609664,
        216172782113783808, 504403158265495552, 1008806316530991104, 2017612633061982208, 4035225266123964416, 8070450532247928832, 16140901064495857664, 13835058055282163712,
        0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0,
        3, 7, 14, 28, 56, 112, 224, 192,
        771, 1799, 3598, 7196, 14392, 28784, 57568, 49344,
        197379, 460551, 921102, 1842204, 3684408, 7368816, 14737632, 12632256,
        50529027, 117901063, 235802126, 471604252, 943208504, 1886417008, 3772834016, 3233857728,
        12935430915, 30182672135, 60365344270, 120730688540, 241461377080, 482922754160, 965845508320, 827867578560,
        3311470314243, 7726764066567, 15453528133134, 30907056266268, 61814112532536, 123628225065072, 247256450130144, 211934100111552,
        847736400446211, 1978051601041159, 3956103202082318, 7912206404164636, 15824412808329272, 31648825616658544, 63297651233317088, 54255129628557504,
    ],
];

#[rustfmt::skip]
pub const DOUBLE_SUPPORTED_PAWN_MASKS: [[u64; 64]; 2] = [
    [
        0, 0, 0, 0, 0, 0, 0, 0,
        2, 5, 10, 20, 40, 80, 160, 64,
        512, 1280, 2560, 5120, 10240, 20480, 40960, 16384,
        131072, 327680, 655360, 1310720, 2621440, 5242880, 10485760, 4194304,
        33554432, 83886080, 167772160, 335544320, 671088640, 1342177280, 2684354560, 1073741824,
        8589934592, 21474836480, 42949672960, 85899345920, 171798691840, 343597383680, 687194767360, 274877906944,
        2199023255552, 5497558138880, 10995116277760, 21990232555520, 43980465111040, 87960930222080, 175921860444160, 70368744177664,
        562949953421312, 1407374883553280, 2814749767106560, 5629499534213120, 11258999068426240, 22517998136852480, 45035996273704960, 18014398509481984
    ],
    [
        512, 1280, 2560, 5120, 10240, 20480, 40960, 16384,
        131072, 327680, 655360, 1310720, 2621440, 5242880, 10485760, 4194304,
        33554432, 83886080, 167772160, 335544320, 671088640, 1342177280, 2684354560, 1073741824,
        8589934592, 21474836480, 42949672960, 85899345920, 171798691840, 343597383680, 687194767360, 274877906944,
        2199023255552, 5497558138880, 10995116277760, 21990232555520, 43980465111040, 87960930222080, 175921860444160, 70368744177664,
        562949953421312, 1407374883553280, 2814749767106560, 5629499534213120, 11258999068426240, 22517998136852480, 45035996273704960, 18014398509481984,
        144115188075855872, 360287970189639680, 720575940379279360, 1441151880758558720, 2882303761517117440, 5764607523034234880, 11529215046068469760, 4611686018427387904,
        0, 0, 0, 0, 0, 0, 0, 0
    ],
];

#[rustfmt::skip]
pub const ISOLATED_PAWN_MASKS: [u64; 8] = [
    144680345676153346, 361700864190383365, 723401728380766730, 1446803456761533460, 2893606913523066920, 5787213827046133840, 11574427654092267680, 4629771061636907072,
];

#[rustfmt::skip]
pub const DOUBLED_PAWN_MASK: [u64; 64] = [
    72340172838076672, 144680345676153344, 289360691352306688, 578721382704613376, 1157442765409226752, 2314885530818453504, 4629771061636907008, 9259542123273814016,
    72340172838076417, 144680345676152834, 289360691352305668, 578721382704611336, 1157442765409222672, 2314885530818445344, 4629771061636890688, 9259542123273781376,
    72340172838011137, 144680345676022274, 289360691352044548, 578721382704089096, 1157442765408178192, 2314885530816356384, 4629771061632712768, 9259542123265425536,
    72340172821299457, 144680345642598914, 289360691285197828, 578721382570395656, 1157442765140791312, 2314885530281582624, 4629771060563165248, 9259542121126330496,
    72340168543109377, 144680337086218754, 289360674172437508, 578721348344875016, 1157442696689750032, 2314885393379500064, 4629770786759000128, 9259541573518000256,
    72339073326448897, 144678146652897794, 289356293305795588, 578712586611591176, 1157425173223182352, 2314850346446364704, 4629700692892729408, 9259401385785458816,
    72058697861366017, 144117395722732034, 288234791445464068, 576469582890928136, 1152939165781856272, 2305878331563712544, 4611756663127425088, 9223513326254850176,
    282578800148737, 565157600297474, 1130315200594948, 2260630401189896, 4521260802379792, 9042521604759584, 18085043209519168, 36170086419038336,
];
pub const CENTER_MASK: u64 = 103481868288;
#[rustfmt::skip]
pub const KING_SHELTER_MASK: [[u64; 64]; 2] = [
    [
        1792, 1792, 3584, 7168, 14336, 28672, 57344, 57344,
        458752, 458752, 917504, 1835008, 3670016, 7340032, 14680064, 14680064,
        117440512, 117440512, 234881024, 469762048, 939524096, 1879048192, 3758096384, 3758096384,
        30064771072, 30064771072, 60129542144, 120259084288, 240518168576, 481036337152, 962072674304, 962072674304,
        7696581394432, 7696581394432, 15393162788864, 30786325577728, 61572651155456, 123145302310912, 246290604621824, 246290604621824,
        1970324836974592, 1970324836974592, 3940649673949184, 7881299347898368, 15762598695796736, 31525197391593472, 63050394783186944, 63050394783186944,
        504403158265495552, 504403158265495552, 1008806316530991104, 2017612633061982208, 4035225266123964416, 8070450532247928832, 16140901064495857664, 16140901064495857664,
        0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0,
        7, 7, 14, 28, 56, 112, 224, 224,
        1792, 1792, 3584, 7168, 14336, 28672, 57344, 57344,
        458752, 458752, 917504, 1835008, 3670016, 7340032, 14680064, 14680064,
        117440512, 117440512, 234881024, 469762048, 939524096, 1879048192, 3758096384, 3758096384,
        30064771072, 30064771072, 60129542144, 120259084288, 240518168576, 481036337152, 962072674304, 962072674304,
        7696581394432, 7696581394432, 15393162788864, 30786325577728, 61572651155456, 123145302310912, 246290604621824, 246290604621824,
        1970324836974592, 1970324836974592, 3940649673949184, 7881299347898368, 15762598695796736, 31525197391593472, 63050394783186944, 63050394783186944,
    ]
];
pub const OUTPOST_MASK: [BitBoard; 2] = [BitBoard(16954728004976640), BitBoard(258708618240)];
pub const ROOK_OUTPOST_MASK: [BitBoard; 2] = [BitBoard(55102866016174080), BitBoard(840803009280)];

#[cfg(test)]
mod test {
    use crate::evaluation::{
        CONNECTED_PAWN_BONUS, DOUBLE_SUPPORTED_PAWN_MASKS, OUTPOST_MASK, TEMPO, Value, WHITE,
        connected_pawns, evaluate,
    };
    use laura_core::{BitBoard, Board};
    use std::str::FromStr;

    #[test]
    fn position_evaluation_equal() {
        let board: Board = Board::default();
        assert_eq!(evaluate(&board), TEMPO);
    }

    #[test]
    fn test_evaluation() {
        let board: Board =
            Board::from_str("r2r2k1/ppp2p1p/5qp1/3pnb2/1b1NpQ2/1PN1P3/P1PP1PPP/R3KB1R b KQ - 0 1")
                .unwrap();
        println!("Evaluation: {}", evaluate(&board));
    }

    #[test]
    fn passed_pawn() {
        let board: Board = Board::from_str("8/6k1/8/6p1/1P6/6P1/1K6/8 w - - 0 1").unwrap();
        println!("Evaluation: {}", evaluate(&board));
    }

    #[test]
    fn doubled_pawn() {
        let board: Board = Board::from_str("8/6k1/8/1P4p1/1P6/6P1/1K6/8 w - - 0 1").unwrap();
        println!("Evaluation: {}", evaluate(&board));
    }

    #[test]
    fn phalanx() {
        let board: Board =
            Board::from_str("rnbqkbnr/pppppppp/8/7P/8/8/PPPPPPP1/RNBQKBNR w KQkq - 0 1").unwrap();
        let pawns: BitBoard = board.allied_pawns();
        let phalanx: BitBoard = pawns.left_for::<WHITE>() | pawns.right_for::<WHITE>();
        println!("Phalanx: {}", phalanx);
        println!("{}", phalanx & pawns);
    }

    #[test]
    fn connected() {
        let board: Board = Board::from_str(
            "rnbqkbnr/p4p1p/2p1p1p1/1p1p4/1P6/P3PNP1/2PP1P1P/RNBQKB1R w KQkq - 0 1",
        )
        .unwrap();
        let pawns: BitBoard = board.allied_pawns();
        let connected: BitBoard = connected_pawns::<WHITE>(pawns);
        let mut eval: Value = Value(0, 0);
        for square in connected {
            eval += CONNECTED_PAWN_BONUS[square.rank().to_index() ^ (7 * WHITE)]
        }
        println!("{}", connected);
        println!("Connected Pawn Bonus: {:?}", eval);
    }

    #[test]
    fn double_supported() {
        let board: Board = Board::from_str(
            "rnbqkbnr/p4p1p/2p1p1p1/1p1p4/1P6/P3PNP1/2PP1P1P/RNBQKB1R w KQkq - 0 1",
        )
        .unwrap();
        let pawns: BitBoard = board.allied_pawns();
        let mut eval: Value = Value(0, 0);
        let mut supported: BitBoard = BitBoard::EMPTY;
        for square in pawns {
            if (pawns.0 & DOUBLE_SUPPORTED_PAWN_MASKS[WHITE][square.to_index()]).count_ones() >= 2 {
                supported = supported.set_square(square);
            }
        }
        for square in pawns {
            if (pawns.0 & DOUBLE_SUPPORTED_PAWN_MASKS[WHITE][square.to_index()]).count_ones() >= 2 {
                eval += CONNECTED_PAWN_BONUS[square.rank().to_index() ^ (7 * WHITE)]
            }
        }
        println!("{}", supported);
        println!("Double Supported Pawn Bonus: {:?}", eval);
    }

    #[test]
    fn generate_outpost_knight() {
        let board: Board =
            Board::from_str("r2r2k1/pp3pbp/3p2p1/3Np3/2P1P2q/P4P2/1P1Q2PP/1K1R3R w - - 2 21")
                .unwrap();
        let knights: BitBoard = board.allied_knights();
        let pawns: BitBoard = board.allied_pawns();
        let enemy_pawns: BitBoard = board.enemy_pawns();
        let candidate: BitBoard = knights & OUTPOST_MASK[WHITE];
        let mut outpost_knights: BitBoard = BitBoard::EMPTY;
        for square in candidate {
            if enemy_pawns.0 & DOUBLE_SUPPORTED_PAWN_MASKS[WHITE ^ 1][square.to_index()] == 0 {
                let count: u32 =
                    (pawns.0 & DOUBLE_SUPPORTED_PAWN_MASKS[WHITE][square.to_index()]).count_ones();
                assert_eq!(count, 2);
                outpost_knights = outpost_knights.set_square(square);
            }
        }
        println!("Outpost: {}", outpost_knights)
    }
}
