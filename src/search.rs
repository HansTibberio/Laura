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

// src/search.rs

//! Search implementation

use crate::config::{LMR_CAP_HIST_CENTER, LMR_CAP_HIST_DIV, LMR_CAP_HIST_MAX};
use crate::{
    config::{
        ASPIRATION_DEPTH_THRESHOLD, ASPIRATION_MARGIN, HLP_BASE, HLP_DEPTH_MULT, HLP_IMPROVING,
        HLP_MAX_DEPTH, INFINITY, LMR_CUT_NODE, LMR_DEEPER_MARGIN, LMR_GIVES_CHECK, LMR_HIST_DIV,
        LMR_HIST_MAX, LMR_LOWER_DEPTH, LMR_NON_PV, LMR_NOT_IMPROVING, LMR_SCALE,
        LMR_SHALLOWER_MARGIN, LMR_TABLE, LMR_TABLE_NOISY, LMR_THRESHOLD, LMR_TT_CAPTURE, LMR_TT_PV,
        MATE, MAX_DELTA, MAX_MATE, MAX_PLY, SE_BETA_SCALE, SE_DOUBLE_LIMIT, SE_DOUBLE_MARGIN,
        SE_MIN_DEPTH, SE_TT_DEPTH_MARGIN, TM_MIN_DEPTH,
    },
    movepicker::{MovePicker, Stage, captured_type, moving_piece},
    position::Position,
    see::SEE,
    tables::CorrKeys,
    thread::{ContKeys, Thread, TriedMove, TriedMoves},
    transposition::{BoundType, EntryHit, TranspositionTable},
    wdl::{to_cp, wdl, wdl_material},
};
use laura_core::{BitBoard, Board, Color, Move, MoveType, Piece, PieceType};
use std::{fmt, mem::MaybeUninit, slice};

pub type Score = i32;
pub type Evaluation = i32;

pub trait ThreadType {
    const MAIN: bool;
    const PRINT: bool;
}
pub struct MainThread;
pub struct WorkerThread;
pub struct BenchThread;

impl ThreadType for MainThread {
    const MAIN: bool = true;
    const PRINT: bool = true;
}
impl ThreadType for WorkerThread {
    const MAIN: bool = false;
    const PRINT: bool = false;
}
impl ThreadType for BenchThread {
    const MAIN: bool = true;
    const PRINT: bool = false;
}

#[derive(Debug, Clone, Copy)]
pub struct PrincipalVariation {
    // Only moves[..len] is initialized: one of these lives in every node, so the
    // array must not be written until there is a line to store.
    moves: [MaybeUninit<Move>; MAX_PLY],
    len: usize,
}

impl fmt::Display for PrincipalVariation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.is_empty() {
            write!(f, "pv ")?;
        }

        for &mv in self.as_slice().iter().take(16) {
            write!(f, "{mv} ")?;
        }
        Ok(())
    }
}

impl Default for PrincipalVariation {
    #[inline(always)]
    fn default() -> Self {
        Self {
            moves: [const { MaybeUninit::uninit() }; MAX_PLY],
            len: 0,
        }
    }
}

impl PrincipalVariation {
    #[inline(always)]
    pub fn push(&mut self, mv: Move) {
        if self.len < MAX_PLY {
            self.moves[self.len].write(mv);
            self.len += 1;
        }
    }

    #[inline(always)]
    pub fn as_slice(&self) -> &[Move] {
        // SAFETY: the first len moves are always initialized.
        unsafe { slice::from_raw_parts(self.moves.as_ptr().cast::<Move>(), self.len) }
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline(always)]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    #[inline(always)]
    pub fn push_line(&mut self, mv: Move, old: &PrincipalVariation) {
        let len: usize = old.len.min(MAX_PLY - 1);
        self.moves[0].write(mv);
        self.moves[1..=len].copy_from_slice(&old.moves[..len]);
        self.len = len + 1;
    }
}

impl Position {
    pub fn iterative_deepening<T>(&mut self, thread: &mut Thread, ttable: &TranspositionTable)
    where
        T: ThreadType,
    {
        let start_depth: usize = (thread.id & 0b111) + 1;
        let max_depth: usize = thread
            .time_manager
            .time_control()
            .depth()
            .unwrap_or(MAX_PLY);

        // Root material, input of the WDL model used for the UCI output.
        let material: i32 = wdl_material(self.board());

        // Best move stability tracking (time management, main thread only)
        let mut prev_best: Option<Move> = None;
        let mut stability: usize = 0;

        // Main Iterative Deepening Loop
        for depth in start_depth..=max_depth {
            if thread.depth > MAX_PLY || thread.time_manager.stop_soft() {
                break;
            }

            let score: Score = self.aspiration_window(thread, ttable, depth);

            if thread.time_manager.stopped() {
                break;
            }

            thread.score = score;
            thread.depth += 1;

            if T::MAIN {
                if T::PRINT {
                    uci_printer(thread, ttable, material);
                }

                // Rescale the soft limit: more time when the best move is unstable
                // or shares the effort with alternatives, less when it is clear.
                let best: Option<Move> = thread.principal_variation.as_slice().first().copied();
                if best == prev_best {
                    stability += 1;
                } else {
                    stability = 0;
                    prev_best = best;
                }

                if depth >= TM_MIN_DEPTH
                    && let Some(best) = best
                {
                    let best_nodes: u64 =
                        thread.root_nodes[best.get_src() as usize][best.get_dest() as usize];
                    let fraction: f64 = best_nodes as f64 / thread.nodes.max(1) as f64;
                    thread.time_manager.update_soft(stability, fraction);
                }
            }
        }

        if T::PRINT && thread.time_manager.stopped() {
            uci_printer(thread, ttable, material);
        }
    }

    fn aspiration_window(
        &mut self,
        thread: &mut Thread,
        ttable: &TranspositionTable,
        depth: usize,
    ) -> Score {
        let mut root_pv: PrincipalVariation = PrincipalVariation::default();
        let mut delta: Score = ASPIRATION_MARGIN;
        let mut search_depth: usize = depth;

        let use_window: bool = depth >= ASPIRATION_DEPTH_THRESHOLD
            && thread.completed > 0
            && thread.score.abs() < MAX_MATE;

        let (mut alpha, mut beta) = if use_window {
            (
                (thread.score - delta).max(-INFINITY),
                (thread.score + delta).min(INFINITY),
            )
        } else {
            (-INFINITY, INFINITY)
        };

        loop {
            let score: Score = self.alphabeta::<true>(
                thread,
                ttable,
                search_depth,
                alpha,
                beta,
                &mut root_pv,
                true,
                false,
            );

            if thread.time_manager.stopped() {
                return -INFINITY;
            }

            if score <= alpha {
                // Fail-low: set beta to the midpoint, widen the window below the score, and restore the search depth.
                beta = (alpha + beta) / 2;
                alpha = (score - delta).max(-INFINITY);
                search_depth = depth;
            } else if score >= beta {
                // Fail-high: save the principal variation and reduce the search depth.
                beta = (score + delta).min(INFINITY);
                if !root_pv.is_empty() {
                    thread.principal_variation = root_pv;
                }
                if score.abs() < MAX_MATE {
                    search_depth = search_depth
                        .saturating_sub(1)
                        .max(depth.saturating_sub(3))
                        .max(1);
                }
            } else {
                thread.principal_variation = root_pv;
                thread.completed = depth;
                return score;
            }

            delta += delta / 2;
            if delta >= MAX_DELTA {
                alpha = -INFINITY;
                beta = INFINITY;
            }
        }
    }

    // Alpha-Beta with Fail-Soft
    #[allow(non_upper_case_globals, clippy::too_many_arguments)]
    fn alphabeta<const RootNode: bool>(
        &mut self,
        thread: &mut Thread,
        ttable: &TranspositionTable,
        mut depth: usize,
        mut alpha: i32,
        mut beta: i32,
        node_pv: &mut PrincipalVariation,
        do_null: bool,
        cut_node: bool,
    ) -> Score {
        let mut temp_pv: PrincipalVariation = PrincipalVariation::default();
        let child_pv: &mut PrincipalVariation = &mut temp_pv;
        node_pv.clear();

        let is_pv: bool = beta - alpha > 1;

        // Hard Limit Time Control
        if thread.time_manager.stop_hard(thread.nodes) {
            return 0;
        }

        // Update thread selective depth
        thread.seldepth = if RootNode {
            0
        } else {
            thread.seldepth.max(thread.ply)
        };

        // 1. Check Extension
        // Extends the search depth when the side to move is in check
        let in_check: bool = self.in_check();
        if in_check && is_pv && depth <= 1 {
            depth += 1;
        }

        // 2. Quiescence Search
        // Switches to quiescence search at leaf nodes to avoid evaluating
        // tactically unstable positions caused by captures or checks.
        if depth == 0 || thread.ply >= MAX_PLY {
            return self.quiescence(thread, ttable, alpha, beta, child_pv);
        }

        // Limit the depth
        depth = depth.min(MAX_PLY - 1);

        // Singular verification search: same node, with the TT move excluded.
        let excluded: Option<Move> = thread.stack[thread.ply].excluded;

        // Double extensions accumulated along the current path.
        let double_exts: u8 = if RootNode {
            0
        } else {
            thread.stack[thread.ply - 1].double_exts
        };
        thread.stack[thread.ply].double_exts = double_exts;

        if !RootNode {
            // 3. Mate Distance Pruning.
            // Narrows the search window based on the maximum achievable mate
            // distance from the current ply, avoiding redundant mate searches.
            alpha = alpha.max(mated_in(thread.ply));
            beta = beta.min(mate_in(thread.ply + 1));

            if alpha >= beta {
                return alpha;
            }

            // Stop searching if the position is a rule-based draw
            if self.is_draw() {
                return 0;
            }
        }

        // 4. Probe the Transposition Table
        // The entry (score, bound, static eval) is usable even when it carries no move:
        // fail-low (ALL) nodes are stored with a null move. Move legality only decides
        // whether the move may be used for ordering, never whether the entry is valid.
        let tt_entry: Option<EntryHit> = if excluded.is_some() {
            None
        } else {
            ttable
                .probe(self.key(), thread.ply)
                .filter(|entry| entry.bound != BoundType::None)
        };
        let mut tt_move: Option<Move> = None;

        // TT-PV: this position is a PV node or was stored as one. An excluded-move
        // (singular) search is the same position, so it keeps the parent's flag.
        let tt_pv: bool = if excluded.is_some() {
            thread.stack[thread.ply].tt_pv
        } else {
            is_pv || tt_entry.is_some_and(|entry| entry.pv_node)
        };
        thread.stack[thread.ply].tt_pv = tt_pv;

        if let Some(entry) = tt_entry {
            if !is_pv && entry.depth >= depth && tt_cutoff(&entry, alpha, beta) {
                return entry.score;
            }

            // Only verified when the move is actually going to be used
            if entry.is_legal(self.board()) {
                tt_move = Some(entry.mv);
            }
        }

        // The best move known for this position is tactical (capture or promotion).
        let tt_capture: bool = tt_move.is_some_and(|mv| mv.is_capture() || mv.is_promotion());

        // Static Evaluation
        // The raw evaluation (stored in the TT) is adjusted by the correction histories;
        // the corrected value is kept in the stack and may be refined by the TT score.
        let corr_keys: CorrKeys = if in_check {
            CorrKeys::default()
        } else {
            self.corr_keys()
        };
        let raw_eval: Evaluation;
        let static_eval: Evaluation = if in_check {
            raw_eval = -INFINITY;
            thread.stack[thread.ply].static_eval = -INFINITY;
            -INFINITY
        } else {
            raw_eval = match tt_entry {
                Some(entry) if entry.evaluation != -INFINITY => entry.evaluation,
                _ => self.evaluate(thread),
            };
            let corrected: Evaluation =
                thread.corrected_eval(raw_eval, self.board().side(), &corr_keys);
            thread.stack[thread.ply].static_eval = corrected;

            match tt_entry {
                Some(entry) => tt_adjusted_eval(&entry, corrected),
                None => corrected,
            }
        };

        // 5. Improving
        // Compares the current corrected evaluation with the evaluation two or four
        // plies earlier to determine whether the position is improving.
        let node_eval: Evaluation = thread.stack[thread.ply].static_eval;
        let improving: bool = if in_check {
            false
        } else if thread.ply >= 2 && thread.stack[thread.ply - 2].static_eval != -INFINITY {
            node_eval > thread.stack[thread.ply - 2].static_eval
        } else if thread.ply >= 4 && thread.stack[thread.ply - 4].static_eval != -INFINITY {
            node_eval > thread.stack[thread.ply - 4].static_eval
        } else {
            true
        };

        // 6. Forward static pruning techniques
        if !in_check && !is_pv && excluded.is_none() {
            // 6.1. Reverse Futility Pruning
            // Skips shallow nodes when the static evaluation already exceeds beta
            // by a safe margin, assuming the position is unlikely to fail low.
            let rfp_margin: i32 = 80 * (depth as i32) - 55 * (improving as i32);
            if depth <= 8 && static_eval >= beta + rfp_margin {
                return static_eval;
            }

            // 6.2. Razoring
            // Uses quiescence search to verify whether a shallow position
            // is too far below alpha to justify a full-depth search.
            let razor_margin: i32 = 300 * depth as i32;
            if depth <= 2 && (static_eval + razor_margin) <= alpha {
                let razor_score: Score = self.quiescence(thread, ttable, alpha, beta, child_pv);
                if razor_score <= alpha {
                    return razor_score;
                }
            }

            // 6.3. Null Move Pruning
            // Performs a reduced-depth null move search to detect positions
            // where the side to move can still exceed beta after passing.
            if depth > 3
                && !self.possible_zugzwang()
                && do_null
                && static_eval + 70 * (improving as i32) >= beta
            {
                let r: usize = (4 + depth / 4).min(depth);
                self.push_null(thread);
                let null_score: Score = -self.alphabeta::<false>(
                    thread,
                    ttable,
                    depth - r,
                    -beta,
                    -beta + 1,
                    child_pv,
                    false,
                    false,
                );
                self.pop_move(thread);

                if null_score >= beta {
                    return null_score;
                }
            }
        }

        // 7. Internal Iterative Reduction
        // Reduces the search depth in positions without a transposition table hit,
        // trading depth for faster move ordering and lower search overhead.
        if !RootNode && depth >= 4 && tt_move.is_none() && !in_check && excluded.is_none() {
            depth -= 1;
        }

        let alpha_orig: i32 = alpha;
        let mut best_move: Move = Move::default();
        let mut best_score: i32 = -INFINITY;
        let mut move_count: usize = 0;

        let cont_keys: ContKeys = thread.cont_keys();
        let pawn_key: u64 = if in_check {
            self.pawn_key()
        } else {
            corr_keys.pawn
        };

        let threats: BitBoard = self.threats();
        let mut picker: MovePicker = MovePicker::new(tt_move, thread, cont_keys, pawn_key, threats);

        let mut quiets_tried: TriedMoves<64> = TriedMoves::new();
        let mut caps_tried: TriedMoves<32> = TriedMoves::new();

        // 8. Main Alpha-Beta Loop
        // Iterates over ordered legal moves, searches each candidate and updates
        // the best score and alpha until a beta cutoff or move exhaustion.
        while let Some(mv) = picker.next(self.board(), thread) {
            if excluded == Some(mv) {
                continue;
            }

            move_count += 1;
            let mut score: Score;
            let board: &Board = self.board();
            let side: Color = board.side();

            let is_quiet: bool = !mv.is_capture() && !mv.is_promotion();
            let is_tactical: bool = !is_quiet && !mv.is_underpromotion();
            let piece: Piece = moving_piece(board, mv);
            let quiet_score: i32 = if is_quiet {
                thread.quiet_score(side, piece, mv, &cont_keys, threats)
            } else {
                0
            };
            let tried: TriedMove = TriedMove {
                mv,
                piece,
                captured: if is_tactical {
                    captured_type(board, mv)
                } else {
                    PieceType::King
                },
            };

            // 9. Quiet moves pruning
            // Applies selective pruning heuristics to late or low-value quiet moves
            // in order to reduce the search tree in non-tactical positions.
            if !RootNode && !is_pv && !in_check && is_quiet && best_score > -MAX_MATE {
                // 9.1. History Leaf Pruning
                // Skips quiet moves with consistently poor history scores at shallow depth,
                // assuming they are unlikely to improve alpha.
                let hlp_margin: i32 =
                    HLP_BASE + HLP_DEPTH_MULT * depth as i32 + HLP_IMPROVING * improving as i32;
                if depth <= HLP_MAX_DEPTH && quiet_score < -hlp_margin && !picker.is_refutation(mv)
                {
                    picker.skip_quiets = true;
                    continue;
                }

                // 9.2. Futility Pruning
                // Prunes quiet moves when the static evaluation plus a depth-based margin
                // is still insufficient to raise alpha.
                let futility_margin: i32 = 80 * depth as i32;
                if static_eval + futility_margin < alpha && depth <= 6 {
                    picker.skip_quiets = true;
                    continue;
                }

                // 9.3. Late Move Pruning
                // Skips late quiet moves at shallow depth after enough moves
                // have already been searched.
                if depth < 4 && move_count >= 9 {
                    picker.skip_quiets = true;
                    continue;
                }
            }

            // SEE pruning techniques
            if !RootNode && !is_pv && !in_check && move_count > 1 {
                let see_margin: i32 = if is_quiet {
                    -65 * depth as i32
                } else {
                    -20 * (depth * depth) as i32
                };
                // Good captures already passed SEE >= 0 in the picker, and the margin is negative.
                if best_score > -MAX_MATE
                    && depth <= 9
                    && picker.stage() != Stage::GoodCaptures
                    && !SEE::see(self.board(), mv, see_margin)
                {
                    continue;
                }
            }

            // 10. Singular Extensions
            // If the TT move is the only one that holds the score (every other move
            // fails low against s_beta in a reduced search), it is extended.
            let mut extension: i32 = 0;
            if !RootNode
                && excluded.is_none()
                && depth >= SE_MIN_DEPTH
                && tt_move == Some(mv)
                && let Some(entry) = tt_entry
                && entry.depth + SE_TT_DEPTH_MARGIN >= depth
                && entry.bound != BoundType::UpperBound
                && entry.score.abs() < MAX_MATE
            {
                let s_beta: i32 = entry.score - SE_BETA_SCALE * depth as i32;
                let s_depth: usize = (depth - 1) / 2;
                let mut s_pv: PrincipalVariation = PrincipalVariation::default();

                thread.stack[thread.ply].excluded = Some(mv);
                let s_score: Score = self.alphabeta::<false>(
                    thread,
                    ttable,
                    s_depth,
                    s_beta - 1,
                    s_beta,
                    &mut s_pv,
                    true,
                    cut_node,
                );
                thread.stack[thread.ply].excluded = None;

                if thread.time_manager.stopped() {
                    return 0;
                }

                if s_score < s_beta {
                    // 10.1. Singular (double extension if clearly singular)
                    extension = if !is_pv
                        && s_score < s_beta - SE_DOUBLE_MARGIN
                        && double_exts < SE_DOUBLE_LIMIT
                    {
                        2
                    } else {
                        1
                    };
                } else if !is_pv && s_beta >= beta {
                    // 10.2. Multi-cut: another move also beats beta
                    return s_beta;
                } else if entry.score >= beta || cut_node {
                    // 10.3. Negative extension: the TT move is likely not the only good move
                    extension = -1;
                }
            }

            let mut new_depth: usize = (depth as i32 - 1 + extension) as usize;
            thread.stack[thread.ply].double_exts = double_exts + (extension == 2) as u8;

            let nodes_before: u64 = thread.nodes;
            ttable.prefetch(self.key_after(mv));
            self.push_move(mv, thread);

            // 11. Principal Variation Search
            if move_count == 1 {
                // 11.1. First move: Full Window Search
                let child_cut: bool = !is_pv && !cut_node;
                score = -self.alphabeta::<false>(
                    thread, ttable, new_depth, -beta, -alpha, child_pv, true, child_cut,
                )
            } else {
                // 11.2. Later moves: Null Window Search + Late Moves Reduction
                let reduction: usize =
                    if move_count >= LMR_THRESHOLD && depth >= LMR_LOWER_DEPTH && !in_check {
                        if is_quiet {
                            // Reduction in fractional units (LMR_SCALE = one ply)
                            let mut r: i32 = lmr_base_reduction(depth, move_count);
                            let gives_check: bool = self.in_check();

                            r += LMR_NON_PV * !is_pv as i32;
                            r += LMR_CUT_NODE * cut_node as i32;
                            r += LMR_NOT_IMPROVING * !improving as i32;
                            r -= LMR_GIVES_CHECK * gives_check as i32;
                            r += LMR_TT_CAPTURE * tt_capture as i32;
                            r -= LMR_TT_PV * (tt_pv && !is_pv) as i32;

                            r -= (quiet_score * LMR_SCALE / LMR_HIST_DIV)
                                .clamp(-LMR_HIST_MAX, LMR_HIST_MAX);

                            // Floor division back to whole plies
                            r.div_euclid(LMR_SCALE).clamp(1, (depth - 1) as i32) as usize
                        } else {
                            // Tactical moves reduction
                            let mut r: i32 = lmr_noisy_reduction(depth, move_count);

                            // Capture history, centered on its typical value for reduced captures
                            if mv.is_capture() {
                                let capture_score: i32 =
                                    thread.capture_history.get_score(piece, mv, tried.captured);
                                r -= ((capture_score - LMR_CAP_HIST_CENTER) * LMR_SCALE
                                    / LMR_CAP_HIST_DIV)
                                    .clamp(-LMR_CAP_HIST_MAX, LMR_CAP_HIST_MAX);
                            }

                            r.div_euclid(LMR_SCALE).clamp(1, (depth - 1) as i32) as usize
                        }
                    } else {
                        0
                    };

                // 11.3. Reduced depth + Null Window Search
                score = -self.alphabeta::<false>(
                    thread,
                    ttable,
                    new_depth.saturating_sub(reduction),
                    -alpha - 1,
                    -alpha,
                    child_pv,
                    true,
                    true,
                );

                // 11.4. If it fails high, and it has been reduced, let's re-search with Full depth & Null Window
                if score > alpha && reduction > 0 {
                    let reduced_depth: usize = new_depth.saturating_sub(reduction);

                    // 11.4.1. Deeper / shallower: how far the reduced score beat the best
                    // score so far decides the depth of the full re-search.
                    let deeper: bool = score > best_score + LMR_DEEPER_MARGIN;
                    let shallower: bool = score < best_score + LMR_SHALLOWER_MARGIN;
                    new_depth = (new_depth as i32 + deeper as i32 - shallower as i32) as usize;

                    if new_depth > reduced_depth {
                        score = -self.alphabeta::<false>(
                            thread,
                            ttable,
                            new_depth,
                            -alpha - 1,
                            -alpha,
                            child_pv,
                            true,
                            !cut_node,
                        );
                    }
                }

                // 11.5. If it fails high, and we are in a PV node, re-search with Full Window
                if score > alpha && is_pv {
                    score = -self.alphabeta::<false>(
                        thread, ttable, new_depth, -beta, -alpha, child_pv, true, false,
                    );
                }
            }
            self.pop_move(thread);

            if RootNode {
                thread.root_nodes[mv.get_src() as usize][mv.get_dest() as usize] +=
                    thread.nodes - nodes_before;
            }

            if thread.time_manager.stopped() {
                return 0;
            }

            // Best move and alpha update
            if score > best_score {
                best_score = score;

                if score > alpha {
                    alpha = score;
                    best_move = mv;
                    if is_pv {
                        node_pv.push_line(best_move, child_pv);
                    }
                }

                // Beta Pruning
                if score >= beta {
                    // Underpromotions are left out of every history table.
                    if is_quiet || is_tactical {
                        thread.update_histories(
                            side,
                            tried,
                            is_quiet,
                            quiets_tried.as_slice(),
                            caps_tried.as_slice(),
                            depth,
                            &cont_keys,
                            pawn_key,
                            threats,
                        );
                    }
                    break;
                }
            }

            // Tracks searched moves that did not produce a cutoff
            if is_quiet {
                quiets_tried.push(tried);
            } else if is_tactical {
                caps_tried.push(tried);
            }
        }

        if move_count == 0 {
            // Only the excluded move was legal: it is trivially singular.
            if excluded.is_some() {
                return alpha;
            }
            if in_check {
                // We are being mated
                return mated_in(thread.ply);
            }
            // Stalemate
            return 0;
        }

        // A singular search result is only valid without the excluded move:
        // it must never overwrite the real entry of this position.
        if !thread.time_manager.stopped() && excluded.is_none() {
            let bound: BoundType = if best_score >= beta {
                BoundType::LowerBound
            } else if best_score > alpha_orig {
                BoundType::Exact
            } else {
                BoundType::UpperBound
            };

            // Correction History update
            // Only quiet (or no) best moves, outside check, with a non-mate score whose
            // bound is consistent with the direction of the evaluation error.
            let node_eval: Evaluation = thread.stack[thread.ply].static_eval;
            let tactical_best: bool = bound != BoundType::UpperBound
                && (best_move.is_capture() || best_move.is_promotion());
            if !in_check
                && !tactical_best
                && best_score.abs() < MAX_MATE
                && !(bound == BoundType::LowerBound && best_score <= node_eval)
                && !(bound == BoundType::UpperBound && best_score >= node_eval)
            {
                thread.update_correction(
                    self.board().side(),
                    &corr_keys,
                    depth,
                    best_score,
                    node_eval,
                );
            }

            ttable.insert(
                self.key(),
                best_move,
                best_score,
                raw_eval,
                depth,
                bound,
                is_pv,
                thread.ply,
            );
        }

        best_score
    }

    fn quiescence(
        &mut self,
        thread: &mut Thread,
        ttable: &TranspositionTable,
        mut alpha: i32,
        beta: i32,
        node_pv: &mut PrincipalVariation,
    ) -> Score {
        let mut temp_pv: PrincipalVariation = PrincipalVariation::default();
        let child_pv: &mut PrincipalVariation = &mut temp_pv;
        node_pv.clear();

        let is_pv: bool = beta - alpha > 1;

        // Hard Limit Time Control
        if thread.time_manager.stop_hard(thread.nodes) {
            return 0;
        }

        let in_check: bool = self.in_check();
        if thread.ply >= MAX_PLY {
            return if in_check { 0 } else { self.evaluate(thread) };
        }

        // Stop searching if the position is a rule-based draw
        if self.is_draw() {
            return 0;
        }

        // Update thread selective depth
        if thread.ply > thread.seldepth {
            thread.seldepth = thread.ply;
        }

        // Probe the Transposition Table
        let tt_entry: Option<EntryHit> = ttable
            .probe(self.key(), thread.ply)
            .filter(|entry| entry.bound != BoundType::None);
        let mut tt_move: Option<Move> = None;

        if let Some(entry) = tt_entry {
            // Any stored depth (>= 0) is enough for quiescence
            if !is_pv && tt_cutoff(&entry, alpha, beta) {
                return entry.score;
            }

            // Outside of check, quiescence only searches tactical moves:
            // a quiet TT move coming from the main search must not be played here.
            if (in_check || entry.mv.is_capture() || entry.mv.is_promotion())
                && entry.is_legal(self.board())
            {
                tt_move = Some(entry.mv);
            }
        }

        let alpha_orig: i32 = alpha;
        let stand_pat: Evaluation;

        let raw_eval: Evaluation;
        if in_check {
            raw_eval = -INFINITY;
            thread.stack[thread.ply].static_eval = -INFINITY;
            stand_pat = -INFINITY;
        } else {
            // Corrected static evaluation (quiescence reads the tables, never updates them)
            raw_eval = match tt_entry {
                Some(entry) if entry.evaluation != -INFINITY => entry.evaluation,
                _ => self.evaluate(thread),
            };
            let corrected: Evaluation =
                thread.corrected_eval(raw_eval, self.board().side(), &self.corr_keys());
            thread.stack[thread.ply].static_eval = corrected;

            stand_pat = match tt_entry {
                Some(entry) => tt_adjusted_eval(&entry, corrected),
                None => corrected,
            };

            // Standing Pat Pruning
            // Fail-soft beta cutoff
            if stand_pat >= beta {
                return stand_pat;
            }

            // Improve alpha
            if stand_pat > alpha {
                alpha = stand_pat;
            }
        }

        // Built after the stand pat cutoff, where most quiescence nodes end.
        // Quiet moves (and so the pawn key and threats) are only needed for check evasions.
        let (pawn_key, threats): (u64, BitBoard) = if in_check {
            (self.pawn_key(), self.threats())
        } else {
            (0, BitBoard::EMPTY)
        };
        let mut picker: MovePicker =
            MovePicker::new_qsearch(tt_move, thread.cont_keys(), pawn_key, threats);
        picker.skip_quiets = !in_check;

        let mut best_score: Score = stand_pat;
        let mut best_move: Move = Move::default();
        let mut move_count: usize = 0;

        // Main Quiescence Loop
        while let Some(mv) = picker.next(self.board(), thread) {
            move_count += 1;

            if !in_check && mv.is_capture() && !mv.is_promotion() {
                let captured = SEE::piece_value(if mv.get_type() == MoveType::EnPassant {
                    PieceType::Pawn
                } else {
                    unsafe {
                        self.board()
                            .piece_on(mv.get_dest())
                            .unwrap_unchecked()
                            .piece_type()
                    }
                });

                // Quiescence Delta Pruning
                if !is_pv && (best_score + captured + 200) < alpha {
                    continue;
                }

                // Quiescence SEE Pruning
                // The picker already ran this SEE: only its bad captures fail it.
                if move_count > 1 && picker.stage() == Stage::BadCaptures {
                    continue;
                }
            }

            ttable.prefetch(self.key_after(mv));
            self.push_move(mv, thread);

            let score: Score = -self.quiescence(thread, ttable, -beta, -alpha, child_pv);
            self.pop_move(thread);

            if thread.time_manager.stopped() {
                return 0;
            }

            // Best move and alpha update
            if score > best_score {
                best_score = score;

                if score > alpha {
                    alpha = score;
                    best_move = mv;
                    if is_pv {
                        node_pv.push_line(best_move, child_pv);
                    }
                }

                // Beta Pruning
                if alpha >= beta {
                    break;
                }
            }
        }

        if move_count == 0 && in_check {
            // We are being mated
            return mated_in(thread.ply);
        }

        if !thread.time_manager.stopped() {
            let bound: BoundType = if best_score >= beta {
                BoundType::LowerBound
            } else if best_score > alpha_orig {
                BoundType::Exact
            } else {
                BoundType::UpperBound
            };

            ttable.insert(
                self.key(),
                best_move,
                best_score,
                raw_eval,
                0,
                bound,
                is_pv,
                thread.ply,
            );
        }

        best_score
    }
}

// Returns true if a TT entry's bound proves the score is outside (or equal to) the window.
#[inline(always)]
fn tt_cutoff(entry: &EntryHit, alpha: i32, beta: i32) -> bool {
    match entry.bound {
        BoundType::Exact => true,
        BoundType::LowerBound => entry.score >= beta,
        BoundType::UpperBound => entry.score <= alpha,
        BoundType::None => false,
    }
}

// Uses the TT score instead of the static evaluation when its bound proves it more accurate.
#[inline(always)]
fn tt_adjusted_eval(entry: &EntryHit, eval: Evaluation) -> Evaluation {
    match entry.bound {
        BoundType::Exact => entry.score,
        BoundType::LowerBound if entry.score > eval => entry.score,
        BoundType::UpperBound if entry.score < eval => entry.score,
        _ => eval,
    }
}

#[inline(always)]
fn mate_in(ply: usize) -> i32 {
    MATE - ply as i32
}

#[inline(always)]
fn mated_in(ply: usize) -> i32 {
    -MATE + ply as i32
}

#[inline(always)]
fn uci_printer(thread: &mut Thread, ttable: &TranspositionTable, material: i32) {
    let is_mate: bool = thread.score.abs() >= MAX_MATE;

    let score: String = if is_mate {
        let mate_in: i32 = (MATE - thread.score.abs() + 1) / 2;

        if thread.score > 0 {
            format!("mate {}", mate_in)
        } else {
            format!("mate -{}", mate_in)
        }
    } else if thread.options.normalize {
        format!("cp {}", to_cp(thread.score, material))
    } else {
        format!("cp {}", thread.score)
    };

    let wdl: String = if !thread.options.show_wdl {
        String::new()
    } else if is_mate {
        if thread.score > 0 {
            " wdl 1000 0 0".to_string()
        } else {
            " wdl 0 0 1000".to_string()
        }
    } else {
        let (w, d, l) = wdl(thread.score, material);
        format!(" wdl {w} {d} {l}")
    };

    let time: u128 = thread.time_manager.elapsed().as_millis().max(1);
    let nodes: u64 = thread.time_manager.nodes();
    let nps: u128 = (nodes as u128 * 1000) / time;
    println!(
        "info depth {} seldepth {} score {}{} time {} nodes {} nps {} hashfull {} {}",
        thread.depth,
        thread.seldepth,
        score,
        wdl,
        time,
        nodes,
        nps,
        ttable.hash_full(),
        thread.principal_variation
    );
}

// Base late move reduction for quiets moves, in LMR_SCALE units (1024 = one ply).
#[inline(always)]
pub fn lmr_base_reduction(depth: usize, move_count: usize) -> i32 {
    LMR_TABLE[depth.min(63)][move_count.min(63)]
}

// Base late move reduction for tactical moves, in LMR_SCALE units (1024 = one ply).
#[inline(always)]
pub fn lmr_noisy_reduction(depth: usize, move_count: usize) -> i32 {
    LMR_TABLE_NOISY[depth.min(63)][move_count.min(63)]
}
