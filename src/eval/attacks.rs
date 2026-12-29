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

// src/eval/attacks.rs

//! Attack maps shared by every piece term.

use crate::eval::{BLACK, WHITE, masks::RELATIVE_RANKS};
use laura_core::{
    BitBoard, Board, PieceType, Square, get_between, get_bishop_attacks, get_bishop_rays,
    get_king_attacks, get_rook_attacks, get_rook_rays,
};

// Index of the union of all attacks.
pub const ALL: usize = 6;

// One rank forward from the point of view of COLOR.
#[inline(always)]
pub fn up<const COLOR: usize>(bitboard: BitBoard) -> BitBoard {
    if COLOR == WHITE {
        BitBoard(bitboard.0 << 8)
    } else {
        BitBoard(bitboard.0 >> 8)
    }
}

#[inline(always)]
pub fn pawn_attacks<const COLOR: usize>(pawns: BitBoard) -> BitBoard {
    pawns.up_left_for::<COLOR>() | pawns.up_right_for::<COLOR>()
}

// Rank from the point of view of COLOR (0 to 7).
#[inline(always)]
pub fn relative_rank<const COLOR: usize>(square: Square) -> usize {
    square.rank().to_index() ^ (7 * COLOR)
}

// King distance between two squares.
#[inline(always)]
pub fn distance(a: Square, b: Square) -> i32 {
    let files: usize = a.file().to_index().abs_diff(b.file().to_index());
    let ranks: usize = a.rank().to_index().abs_diff(b.rank().to_index());
    files.max(ranks) as i32
}

// Position data and attack maps. Pawn and king attacks are filled on creation;
// the piece evaluation adds the rest as it goes.
pub struct Attacks {
    pub occupied: BitBoard,
    pub pieces: [[BitBoard; 6]; 2],
    pub sides: [BitBoard; 2],
    pub king: [Square; 2],
    // Squares around each king whose attack counts as king pressure.
    pub king_ring: [BitBoard; 2],
    // Attacks by color and piece type; the last entry is the union.
    pub by_piece: [[BitBoard; 7]; 2],
    // Squares attacked at least twice by each side.
    pub twice: [BitBoard; 2],
    // Pieces of either color that alone shield each king from an enemy slider.
    pub blockers: [BitBoard; 2],
    // Squares that count for the mobility of each side.
    pub mobility_area: [BitBoard; 2],
}

impl Attacks {
    pub fn new(board: &Board) -> Self {
        let sides: [BitBoard; 2] = board.sides_bitboard;
        let by_type = |color: usize| -> [BitBoard; 6] {
            std::array::from_fn(|piece| board.pieces_bitboard[piece] & sides[color])
        };
        let pieces: [[BitBoard; 6]; 2] = [by_type(WHITE), by_type(BLACK)];
        let king_of = |color: usize| -> Square {
            // Every legal position has both kings
            pieces[color][PieceType::KING].to_square().unwrap()
        };

        let mut attacks: Attacks = Attacks {
            occupied: sides[WHITE] | sides[BLACK],
            pieces,
            sides,
            king: [king_of(WHITE), king_of(BLACK)],
            king_ring: [BitBoard::EMPTY; 2],
            by_piece: [[BitBoard::EMPTY; 7]; 2],
            twice: [BitBoard::EMPTY; 2],
            blockers: [BitBoard::EMPTY; 2],
            mobility_area: [BitBoard::EMPTY; 2],
        };
        attacks.set_up_side::<WHITE>();
        attacks.set_up_side::<BLACK>();
        attacks.set_mobility_area::<WHITE>();
        attacks.set_mobility_area::<BLACK>();
        attacks
    }

    fn set_up_side<const COLOR: usize>(&mut self) {
        let pawns: BitBoard = self.pieces[COLOR][PieceType::PAWN];
        let king: Square = self.king[COLOR];

        let left: BitBoard = pawns.up_left_for::<COLOR>();
        let right: BitBoard = pawns.up_right_for::<COLOR>();
        let pawn_attacks: BitBoard = left | right;
        let king_attacks: BitBoard = get_king_attacks(king);

        self.by_piece[COLOR][PieceType::PAWN] = pawn_attacks;
        self.by_piece[COLOR][PieceType::KING] = king_attacks;
        self.by_piece[COLOR][ALL] = pawn_attacks | king_attacks;
        self.twice[COLOR] = (left & right) | (pawn_attacks & king_attacks);

        // The ring is centered away from the edges so that it always has nine squares.
        // Squares guarded by two pawns are not worth attacking.
        let file: usize = king.file().to_index().clamp(1, 6);
        let rank: usize = king.rank().to_index().clamp(1, 6);
        let center: Square = Square::from_index(rank * 8 + file);
        self.king_ring[COLOR] = (get_king_attacks(center) | center.to_bitboard()) & !(left & right);

        // Sliders that would see the king if exactly one piece moved away
        let enemy: &[BitBoard; 6] = &self.pieces[COLOR ^ 1];
        let snipers: BitBoard = (get_bishop_rays(king)
            & (enemy[PieceType::BISHOP] | enemy[PieceType::QUEEN]))
            | (get_rook_rays(king) & (enemy[PieceType::ROOK] | enemy[PieceType::QUEEN]));
        for sniper in snipers {
            // `get_between` includes the sniper itself
            let between: BitBoard =
                get_between(king, sniper) & self.occupied & !sniper.to_bitboard();
            if between.count_bits() == 1 {
                self.blockers[COLOR] |= between;
            }
        }
    }

    // Mobility ignores squares covered by enemy pawns and those taken by our king,
    // queen, and pawns that are blocked or have not left home yet.
    fn set_mobility_area<const COLOR: usize>(&mut self) {
        let own: &[BitBoard; 6] = &self.pieces[COLOR];
        let blocked: BitBoard = if COLOR == WHITE {
            BitBoard(self.occupied.0 >> 8)
        } else {
            BitBoard(self.occupied.0 << 8)
        };
        let home: BitBoard = RELATIVE_RANKS[COLOR][1] | RELATIVE_RANKS[COLOR][2];

        self.mobility_area[COLOR] = !((own[PieceType::PAWN] & (blocked | home))
            | own[PieceType::KING]
            | own[PieceType::QUEEN]
            | self.by_piece[COLOR ^ 1][PieceType::PAWN]);
    }

    // Registers the attacks of one piece.
    #[inline(always)]
    pub fn register(&mut self, color: usize, piece: usize, attacks: BitBoard) {
        self.twice[color] |= self.by_piece[color][ALL] & attacks;
        self.by_piece[color][piece] |= attacks;
        self.by_piece[color][ALL] |= attacks;
    }

    // Attacks of a piece, limited to the pin line when it is pinned to its king.
    #[inline(always)]
    pub fn restrict_to_pin(&self, color: usize, square: Square, attacks: BitBoard) -> BitBoard {
        if (self.blockers[color] & square.to_bitboard()).is_empty() {
            return attacks;
        }

        let king: Square = self.king[color];
        attacks & (get_between(king, square) | beyond(king, square))
    }
}

// Squares on the ray from king through square, past square.
#[inline(always)]
fn beyond(king: Square, square: Square) -> BitBoard {
    let target: BitBoard = square.to_bitboard();
    let (open, shut): (BitBoard, BitBoard) = if (get_rook_rays(king) & target).is_empty() {
        (
            get_bishop_attacks(king, BitBoard::EMPTY),
            get_bishop_attacks(king, target),
        )
    } else {
        (
            get_rook_attacks(king, BitBoard::EMPTY),
            get_rook_attacks(king, target),
        )
    };
    open & !shut
}
