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

// src/eval/trace.rs

//! Score accumulation and tuning trace.

use crate::eval::{WHITE, value::Value};

// Receives every weight used by the evaluation and how many times it was used.
pub trait Trace {
    // Linear term, with a positive count for White and a negative one for Black.
    fn linear(&mut self, weight: &'static Value, count: i32);

    // Danger units added against the king of color.
    fn danger(&mut self, color: usize, weight: &'static Value, count: i32);
}

// Trace used by the engine: records nothing.
#[derive(Default)]
pub struct NoTrace;

impl Trace for NoTrace {
    #[inline(always)]
    fn linear(&mut self, _: &'static Value, _: i32) {}

    #[inline(always)]
    fn danger(&mut self, _: usize, _: &'static Value, _: i32) {}
}

// Running evaluation, from White's point of view.
#[derive(Default)]
pub struct Eval<T: Trace> {
    pub score: Value,
    // Danger units accumulated against each king.
    pub danger: [Value; 2],
    pub trace: T,
}

impl<T: Trace> Eval<T> {
    // Adds count times a weight in favor of COLOR.
    #[inline(always)]
    pub fn add<const COLOR: usize>(&mut self, weight: &'static Value, count: i32) {
        let signed: i32 = if COLOR == WHITE { count } else { -count };
        self.score += *weight * signed;
        self.trace.linear(weight, signed);
    }

    // Adds count times a danger weight against the king of COLOR.
    #[inline(always)]
    pub fn add_danger<const COLOR: usize>(&mut self, weight: &'static Value, count: i32) {
        self.danger[COLOR] += *weight * count;
        self.trace.danger(COLOR, weight, count);
    }
}
