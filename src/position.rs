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

// src/position.rs

//! Position management.

use crate::{config::MAX_PLY, eval, tables::CorrKeys, thread::Thread};
use laura_core::{
    AllMoves, BitBoard, Board, Color, Move, Piece, PieceType, Zobrist, enumerate_legal_moves,
    get_bishop_attacks, get_king_attacks, get_knight_attacks, get_pawn_attacks, get_rook_attacks,
};
use std::time::{Duration, Instant};

fn perft<const DIV: bool>(board: &Board, depth: u8) -> u64 {
    let start: Instant = Instant::now();
    let total_nodes: u64 = if DIV {
        divide(board, depth)
    } else {
        laura_core::perft(board, depth as usize)
    };
    let duration: Duration = start.elapsed();

    let nps: f64 = total_nodes as f64 / duration.as_secs_f64();
    println!("{total_nodes} nodes in {duration:?} -> {nps:.0} nodes/s");

    total_nodes
}

fn divide(board: &Board, depth: u8) -> u64 {
    let mut total: u64 = 0;

    enumerate_legal_moves::<AllMoves, _>(board, |mv| -> bool {
        let nodes: u64 = laura_core::perft(&board.make_move(mv), depth as usize - 1);
        total += nodes;
        println!("{mv} -> {nodes}");
        true
    });

    total
}

// SplitMix64 finalizer: spreads every input bit over the whole output.
#[inline(always)]
const fn mix(mut z: u64) -> u64 {
    z ^= z >> 30;
    z = z.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z ^= z >> 27;
    z = z.wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

// Order-dependent hash of a set of bitboards (each one keeps its own role).
#[inline(always)]
fn hash_bitboards(bitboards: &[u64]) -> u64 {
    bitboards.iter().fold(
        0x9E37_79B9_7F4A_7C15,
        |hash, &bitboard| mix(hash ^ bitboard),
    )
}

// Copy-make stack. The last board is the current position (the stack is never empty),
// so making a move is a single push and undoing it only shortens the stack.
// The keys are kept apart: repetition detection walks 8-byte keys instead of whole boards.
#[derive(Debug, Clone)]
pub struct Position {
    boards: Vec<Board>,
    keys: Vec<u64>,
}

impl Default for Position {
    fn default() -> Self {
        let board: Board = Board::default();
        Self {
            boards: vec![board],
            keys: vec![board.zobrist.0],
        }
    }
}

impl Position {
    #[inline(always)]
    pub fn board(&self) -> &Board {
        debug_assert!(!self.boards.is_empty());
        // SAFETY: the stack always holds at least the current position.
        unsafe { self.boards.last().unwrap_unchecked() }
    }

    #[inline(always)]
    pub fn key(&self) -> u64 {
        self.board().zobrist.0
    }

    // Replaces the current position, keeping the game history.
    pub fn set_board(&mut self, board: Board) {
        self.boards.pop();
        self.keys.pop();
        self.push_board(board);
    }

    // Replaces the game history (the positions before the current one).
    pub fn set_game(&mut self, history: Vec<Board>) {
        let board: Board = *self.board();
        self.boards = history;
        // Room for a whole search line, so the stack does not grow during the search.
        self.boards.reserve(MAX_PLY + 1);
        self.keys = Vec::with_capacity(self.boards.capacity());
        self.keys.extend(self.boards.iter().map(|b| b.zobrist.0));
        self.push_board(board);
    }

    #[inline(always)]
    fn push_board(&mut self, board: Board) {
        self.keys.push(board.zobrist.0);
        self.boards.push(board);
    }

    pub fn perft(&self, depth: u8) -> u64 {
        let total_nodes: u64 = perft::<false>(self.board(), depth);
        total_nodes
    }

    pub fn divided_perft(&self, depth: u8) -> u64 {
        let total_nodes: u64 = perft::<true>(self.board(), depth);
        total_nodes
    }

    #[inline(always)]
    pub fn push_move(&mut self, mv: Move, thread: &mut Thread) {
        let board: &Board = self.board();
        let piece: Piece = unsafe { board.piece_on(mv.get_src()).unwrap_unchecked() };
        self.push_board(board.make_move(mv));

        thread.push_move(piece, mv)
    }

    // Key of the position after mv, ignoring castling rights and en passant (they only
    // make the guess wrong, never unsafe). Used to prefetch the TT before making the move.
    #[inline(always)]
    pub fn key_after(&self, mv: Move) -> u64 {
        let board: &Board = self.board();
        let mut key: Zobrist = board.zobrist;
        key.hash_side();
        if let Some(captured) = board.piece_on(mv.get_dest()) {
            key.hash_piece(captured, mv.get_dest());
        }
        if let Some(piece) = board.piece_on(mv.get_src()) {
            key.hash_piece(piece, mv.get_src());
            key.hash_piece(
                if mv.is_promotion() {
                    mv.get_prom(board.side())
                } else {
                    piece
                },
                mv.get_dest(),
            );
        }
        // laura_core only hashes the en passant square when a pawn can capture on it.
        if let Some(square) = board.enpassant_square
            && !(get_pawn_attacks(!board.side, square) & board.allied_pawns()).is_empty()
        {
            key.hash_enpassant(square);
        }
        key.0
    }

    #[inline(always)]
    pub fn push_null(&mut self, thread: &mut Thread) {
        self.push_board(self.board().null_move());

        thread.push_null()
    }

    #[inline(always)]
    pub fn pop_move(&mut self, thread: &mut Thread) {
        debug_assert!(self.boards.len() > 1);
        self.boards.pop();
        self.keys.pop();

        thread.pop_move();
    }

    #[inline(always)]
    pub fn evaluate(&self, thread: &mut Thread) -> i32 {
        eval::evaluate(self.board(), self.pawn_key(), &mut thread.pawn_table)
    }

    // Pawn structure key (both colors), shared by the pawn correction and pawn histories.
    #[inline(always)]
    pub fn pawn_key(&self) -> u64 {
        let board: &Board = self.board();
        let pawns: u64 = board.pieces_bitboard[PieceType::PAWN].0;
        hash_bitboards(&[
            pawns & board.sides_bitboard[Color::White as usize].0,
            pawns & board.sides_bitboard[Color::Black as usize].0,
        ])
    }

    // Squares attacked by the side not to move, used to index the butterfly history.
    #[inline(always)]
    pub fn threats(&self) -> BitBoard {
        let board: &Board = self.board();
        let them: Color = !board.side();
        let occupied: BitBoard = board.combined_bitboard();
        let pawns: BitBoard = board.enemy_pawns();

        let mut threats: BitBoard = pawns.up_left(them) | pawns.up_right(them);
        for square in board.enemy_knights() {
            threats |= get_knight_attacks(square);
        }
        for square in board.enemy_bishops() | board.enemy_queens() {
            threats |= get_bishop_attacks(square, occupied);
        }
        for square in board.enemy_rooks() | board.enemy_queens() {
            threats |= get_rook_attacks(square, occupied);
        }
        if let Some(king) = board.enemy_king().to_square() {
            threats |= get_king_attacks(king);
        }
        threats
    }

    // Keys of the position components indexed by the correction histories.
    #[inline(always)]
    pub fn corr_keys(&self) -> CorrKeys {
        let board: &Board = self.board();
        let white: u64 = board.sides_bitboard[Color::White as usize].0;
        let black: u64 = board.sides_bitboard[Color::Black as usize].0;
        let knights: u64 = board.pieces_bitboard[PieceType::KNIGHT].0;
        let bishops: u64 = board.pieces_bitboard[PieceType::BISHOP].0;
        let rooks: u64 = board.pieces_bitboard[PieceType::ROOK].0;
        let queens: u64 = board.pieces_bitboard[PieceType::QUEEN].0;
        let kings: u64 = board.pieces_bitboard[PieceType::KING].0;

        let non_pawn = |side: u64| -> u64 {
            hash_bitboards(&[
                knights & side,
                bishops & side,
                rooks & side,
                queens & side,
                kings & side,
            ])
        };

        CorrKeys {
            pawn: self.pawn_key(),
            non_pawn: [non_pawn(white), non_pawn(black)],
            minor: hash_bitboards(&[
                knights & white,
                bishops & white,
                knights & black,
                bishops & black,
            ]),
            major: hash_bitboards(&[rooks & white, queens & white, rooks & black, queens & black]),
        }
    }

    #[inline(always)]
    pub fn ply(&self) -> usize {
        self.boards.len() - 1
    }

    #[inline(always)]
    pub fn in_check(&self) -> bool {
        self.board().checkers.count_bits() != 0
    }

    #[inline(always)]
    pub fn white(&self) -> bool {
        self.board().side == Color::White
    }

    #[inline(always)]
    pub fn possible_zugzwang(&self) -> bool {
        (self.board().allied_presence() ^ self.board().allied_king() ^ self.board().allied_pawns())
            .is_empty()
    }

    #[inline(always)]
    pub fn is_draw(&self) -> bool {
        // Fifty-move rule
        if self.board().fifty_move >= 100 {
            return true;
        }

        // Threefold repetition
        let key: u64 = self.key();
        let last: usize = self.keys.len() - 1;
        let max_back: usize = (self.board().fifty_move as usize).min(last);
        // The same position cannot come back in fewer than four plies.
        let mut back: usize = 4;
        while back <= max_back {
            // SAFETY: back <= last.
            if unsafe { *self.keys.get_unchecked(last - back) } == key {
                return true;
            }
            back += 2;
        }

        // Insufficient material
        self.is_insufficient_material()
    }

    #[inline(always)]
    fn is_insufficient_material(&self) -> bool {
        let board: &Board = self.board();
        let pawns: BitBoard = board.pawns();
        let rooks: BitBoard = board.rooks();
        let queens: BitBoard = board.queens();

        if !pawns.is_empty() || !rooks.is_empty() || !queens.is_empty() {
            return false;
        }

        let white: BitBoard = board.white_bitboard();
        let black: BitBoard = board.black_bitboard();
        let bishops: BitBoard = board.bishops();
        let knights: BitBoard = board.knights();

        let white_bishops: u32 = (white & bishops).count_bits();
        let black_bishops: u32 = (black & bishops).count_bits();
        let white_knights: u32 = (white & knights).count_bits();
        let black_knights: u32 = (black & knights).count_bits();

        let white_minors: u32 = white_knights + white_bishops;
        let black_minors: u32 = black_knights + black_bishops;

        match (white_minors, black_minors) {
            // KK
            (0, 0) => true,

            // KNK or KBK
            (1, 0) | (0, 1) => true,

            // KNNK
            (2, 0) if white_bishops == 0 => true,
            (0, 2) if black_bishops == 0 => true,

            // KBKB
            (1, 1) if white_knights == 0 && black_knights == 0 => {
                let white_bishop_bb: BitBoard = white & bishops;
                let black_bishop_bb: BitBoard = black & bishops;

                let wb_on_light: bool = !(white_bishop_bb & BitBoard::LIGHT_SQUARES).is_empty();
                let bb_on_light: bool = !(black_bishop_bb & BitBoard::LIGHT_SQUARES).is_empty();

                wb_on_light == bb_on_light
            }

            _ => false,
        }
    }
}
