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

// src/eval/value.rs

//! Packed middlegame/endgame score.

use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

/// A middlegame/endgame score pair packed into a single i32.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Value(i32);

// Builds a packed Value from its middlegame and endgame terms.
#[allow(non_snake_case)]
#[inline(always)]
pub const fn S(mg: i32, eg: i32) -> Value {
    Value((mg << 16) + eg)
}

impl Value {
    pub const ZERO: Value = Value(0);

    // Middlegame term. The rounding constant undoes the borrow that a
    // negative endgame term takes from the upper half.
    #[inline(always)]
    pub const fn mg(self) -> i32 {
        (self.0 + 0x8000) >> 16
    }

    // Endgame term.
    #[inline(always)]
    pub const fn eg(self) -> i32 {
        self.0 as i16 as i32
    }
}

impl Add for Value {
    type Output = Value;

    #[inline(always)]
    fn add(self, rhs: Self) -> Self::Output {
        Value(self.0 + rhs.0)
    }
}

impl AddAssign for Value {
    #[inline(always)]
    fn add_assign(&mut self, rhs: Self) {
        self.0 += rhs.0;
    }
}

impl Sub for Value {
    type Output = Value;

    #[inline(always)]
    fn sub(self, rhs: Self) -> Self::Output {
        Value(self.0 - rhs.0)
    }
}

impl SubAssign for Value {
    #[inline(always)]
    fn sub_assign(&mut self, rhs: Self) {
        self.0 -= rhs.0;
    }
}

impl Neg for Value {
    type Output = Value;

    #[inline(always)]
    fn neg(self) -> Self::Output {
        Value(-self.0)
    }
}

impl Mul<i32> for Value {
    type Output = Value;

    #[inline(always)]
    fn mul(self, rhs: i32) -> Self::Output {
        Value(self.0 * rhs)
    }
}

#[cfg(test)]
mod test {
    use super::{S, Value};

    #[test]
    fn pack_unpack() {
        for (mg, eg) in [
            (0, 0),
            (82, 94),
            (-3, -15),
            (25, -7),
            (-167, 58),
            (4000, -4000),
        ] {
            let value: Value = S(mg, eg);
            assert_eq!((value.mg(), value.eg()), (mg, eg));
        }
    }

    #[test]
    fn arithmetic() {
        let sum: Value = S(10, -20) + S(-35, 5) - S(1, 1);
        assert_eq!((sum.mg(), sum.eg()), (-26, -16));
        let scaled: Value = S(-20, 25) * 2;
        assert_eq!((scaled.mg(), scaled.eg()), (-40, 50));
        let negated: Value = -S(7, -9);
        assert_eq!((negated.mg(), negated.eg()), (-7, 9));
    }
}
