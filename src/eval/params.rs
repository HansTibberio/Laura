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

// src/eval/params.rs

//! Evaluation weights: names, meaning and layout.

use crate::eval::value::Value;

// Declares Params together with its field layout, used by the tuner to map a
// weight index back to its name and to write weights.rs.
macro_rules! define_params {
    ($($(#[$doc:meta])* $name:ident: $kind:ty,)+) => {
        #[repr(C)]
        pub struct Params {
            $($(#[$doc])* pub $name: $kind,)+
        }

        // (field name, number of weights, is an array), in memory order.
        pub const LAYOUT: &[(&str, usize, bool)] = &[
            $((
                stringify!($name),
                size_of::<$kind>() / size_of::<Value>(),
                size_of::<$kind>() != size_of::<Value>(),
            ),)+
        ];
    };
}

define_params! {
    // Material and piece-square tables (a8 first, from White's side)
    // Indexed by piece type.
    piece_value: [Value; 6],
    pawn_table: [Value; 64],
    knight_table: [Value; 64],
    bishop_table: [Value; 64],
    rook_table: [Value; 64],
    queen_table: [Value; 64],
    king_table: [Value; 64],
    bishop_pair: Value,

    // Pawn structure (cached). Ranks are relative to the side
    passed_pawn: [Value; 8],
    isolated_pawn: Value,
    // By file.
    doubled_pawn: [Value; 8],
    // Phalanx or supported pawns, by rank.
    connected_pawn: [Value; 8],
    // Pawns supported by two pawns (head of a chain), by rank.
    double_supported_pawn: [Value; 8],
    central_pawn: Value,
    // All neighbours are ahead and the stop square belongs to an enemy pawn.
    backward_pawn: Value,
    // Isolated or backward pawn on a half-open file.
    weak_unopposed_pawn: Value,
    // Extra terms when no queen is on the board, by rank.
    queenless_passed_pawn: [Value; 8],
    queenless_pawn_advance: [Value; 8],

    // Passed pawns against pieces
    // Stop square is empty, by rank.
    passed_free: [Value; 8],
    // Stop square is not attacked by the enemy, or is defended, by rank.
    passed_safe_stop: [Value; 8],
    // No square up to promotion is attacked by the enemy, by rank.
    passed_safe_path: [Value; 8],
    // King distance to the stop square, times a rank weight.
    passed_own_king: Value,
    passed_enemy_king: Value,
    // Friendly rook behind the pawn on its file.
    passed_rook_behind: Value,

    // Mobility: safe squares reachable by each piece
    knight_mobility: [Value; 9],
    bishop_mobility: [Value; 14],
    rook_mobility: [Value; 15],
    queen_mobility: [Value; 28],

    // Pieces
    // Per supporting pawn, by rank.
    knight_outpost: [Value; 8],
    bishop_outpost: [Value; 8],
    rook_outpost: [Value; 8],
    // Knight one move away from an outpost square.
    knight_reachable_outpost: Value,
    minor_behind_pawn: Value,
    // Distance of each minor piece to its own king: knight, bishop.
    king_protector: [Value; 2],
    // Own pawns on the bishop's color, times (1 + own blocked central pawns).
    bad_bishop: Value,
    // Enemy pawns on the bishop's diagonals.
    bishop_xray_pawns: Value,
    // Bishop that sees both central squares of a long diagonal.
    bishop_long_diagonal: Value,
    // Semi-open and open file.
    rook_open_file: [Value; 2],
    rook_on_seventh: Value,
    rook_on_queen_file: Value,
    // Rook with little mobility boxed in by its own king.
    trapped_rook: Value,
    // Piece pinned to its king or shielding it from a slider, by piece type.
    pinned_piece: [Value; 6],

    // King shelter, by file distance to the edge (4) and rank (8)
    // Nearest own pawn in front of the king; rank 0 = no pawn.
    king_shelter: [Value; 32],
    // Nearest enemy pawn in front of the king that is free to advance.
    king_storm: [Value; 32],
    // Same, when one of our pawns blocks it.
    king_storm_blocked: [Value; 32],
    // No pawns of either side on the king's flank.
    king_pawnless_flank: Value,

    // King danger units (non-linear)
    danger_base: Value,
    // Attacker of the king ring, by piece type.
    danger_attacker: [Value; 6],
    // Attacks on squares next to the king.
    danger_ring_attack: Value,
    // Ring squares attacked by the enemy and defended only by king or queen, or not at all.
    danger_weak_ring: Value,
    // Available checks on safe squares, by piece type.
    danger_safe_check: [Value; 6],
    // Checking squares that are defended.
    danger_unsafe_check: Value,
    // Pieces of either color that shield the king from an enemy slider.
    danger_blocker: Value,
    // Enemy control of the king's flank, and squares controlled twice.
    danger_flank_attack: Value,
    danger_flank_defense: Value,
    // The enemy has no queen.
    danger_no_queen: Value,
    // A knight defends the king.
    danger_knight_defender: Value,
    // Own pawns in front of the king (0 to 3).
    danger_shield: [Value; 4],

    // Threats, by attacked piece type
    threat_by_pawn: [Value; 6],
    threat_by_minor: [Value; 6],
    threat_by_rook: [Value; 6],
    threat_by_king: Value,
    // Attacked and not defended, or attacked twice.
    hanging_piece: Value,
    // Weak piece defended only by the queen.
    weak_queen_protection: Value,
    // Enemy pieces attacked by a safe pawn push.
    threat_by_pawn_push: Value,
    // Safe squares from which a knight or a slider attacks the enemy queen.
    knight_on_queen: Value,
    slider_on_queen: Value,

    // Space, restriction and closed positions
    // Safe central squares behind the pawns, times (own pieces)^2 / 128.
    space: Value,
    // Squares the enemy can reach that we also control and it does not hold firmly.
    restricted: Value,
    // Closedness interactions: closedness (0 to 8) times space / 8, restricted
    // squares / 8 and minor outposts.
    closed_space: Value,
    closed_restricted: Value,
    closed_outpost: Value,
    // Value of each piece by closedness.
    closed_knight: [Value; 9],
    closed_bishop: [Value; 9],
    closed_rook: [Value; 9],
}
