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

// src/eval/tuner.rs

//! Texel tuner for every evaluation weight (only built with the tune feature).
//! Usage: laura tune [--k <K>] [--epochs <N>] [--out <weights.rs>] <file.epd>...

use crate::eval::{
    BLACK, PHASE_MAX, TEMPO, WHITE,
    attacks::Attacks,
    king::{DANGER_EG_DIV, DANGER_MG_DIV},
    params::{LAYOUT, Params},
    pawns::PawnTable,
    phase, piece_terms,
    scale::{SCALE_NORMAL, scale_factor},
    trace::{Eval, Trace},
    value::Value,
    weights::PARAMS,
};
use laura_core::{BitBoard, Board, Color, PieceType};
use std::{fs, str::FromStr, thread};

// Number of weights, each one with a middlegame and an endgame value.
const WEIGHTS: usize = size_of::<Params>() / size_of::<Value>();
const BATCH: usize = 16_384;
const EPOCHS: usize = 60;
// Adam step at the first epoch, in centipawns. It decays to 2 % at the last one.
const LEARNING_RATE: f64 = 1.0;
// Pull of each weight towards its prior: a few hundred positions outweigh it.
const REGULARIZATION: f64 = 1e-9;
// One of every VALIDATION positions is held out to detect overfitting.
const VALIDATION: usize = 20;

type Weights = Vec<[f64; 2]>;
type Coefficient = (u16, i16);

// Trace that stores how many times each weight was used.
struct Recorder {
    linear: Vec<Coefficient>,
    danger: [Vec<Coefficient>; 2],
}

// Index of a weight inside PARAMS.
fn index_of(weight: &'static Value) -> u16 {
    let offset: usize = std::ptr::from_ref(weight).addr() - std::ptr::from_ref(&PARAMS).addr();
    (offset / size_of::<Value>()) as u16
}

fn record(list: &mut Vec<Coefficient>, weight: &'static Value, count: i32) {
    if count == 0 {
        return;
    }
    let index: u16 = index_of(weight);
    match list.iter_mut().find(|(other, _)| *other == index) {
        Some((_, total)) => *total += count as i16,
        None => list.push((index, count as i16)),
    }
}

impl Default for Recorder {
    fn default() -> Self {
        Self {
            linear: Vec::with_capacity(128),
            danger: [Vec::with_capacity(32), Vec::with_capacity(32)],
        }
    }
}

impl Trace for Recorder {
    fn linear(&mut self, weight: &'static Value, count: i32) {
        record(&mut self.linear, weight, count);
    }

    fn danger(&mut self, color: usize, weight: &'static Value, count: i32) {
        record(&mut self.danger[color], weight, count);
    }
}

// One traced position. The coefficients live in Dataset::coefficients: first the
// linear ones, then the danger units of the white king and of the black king.
struct Sample {
    start: u32,
    linear_end: u32,
    white_end: u32,
    end: u32,
    phase: f32,
    // Endgame scale when White and when Black has the advantage.
    scale: [f32; 2],
    tempo: f32,
    result: f32,
}

#[derive(Default)]
struct Dataset {
    samples: Vec<Sample>,
    coefficients: Vec<Coefficient>,
}

// Intermediate values of an evaluation, needed again by the gradient.
struct Forward {
    score: f64,
    endgame_factor: f64,
    danger: [[f64; 2]; 2],
}

impl Dataset {
    fn add(&mut self, board: &Board, result: f32, table: &mut PawnTable) {
        let mut attacks: Attacks = Attacks::new(board);
        let side = |color: usize| -> BitBoard { attacks.pieces[color][PieceType::PAWN] };
        let entry = table.probe(0, [side(WHITE), side(BLACK)], attacks.king);

        let mut eval: Eval<Recorder> = Eval::default();
        entry.trace(&mut eval, board.queens().is_empty());
        piece_terms(&mut eval, &mut attacks, entry);

        let start: usize = self.coefficients.len();
        let Recorder { linear, danger } = eval.trace;
        self.coefficients
            .extend(linear.into_iter().filter(|(_, count)| *count != 0));
        let linear_end: usize = self.coefficients.len();
        self.coefficients.extend(&danger[WHITE]);
        let white_end: usize = self.coefficients.len();
        self.coefficients.extend(&danger[BLACK]);

        let scale = |strong: usize| -> f32 {
            scale_factor(&attacks, entry, strong) as f32 / SCALE_NORMAL as f32
        };
        self.samples.push(Sample {
            start: start as u32,
            linear_end: linear_end as u32,
            white_end: white_end as u32,
            end: self.coefficients.len() as u32,
            phase: phase(board) as f32 / PHASE_MAX as f32,
            scale: [scale(WHITE), scale(BLACK)],
            tempo: if board.side == Color::White {
                TEMPO as f32
            } else {
                -TEMPO as f32
            },
            result,
        });
    }

    fn slice(&self, start: u32, end: u32) -> &[Coefficient] {
        &self.coefficients[start as usize..end as usize]
    }

    // Evaluation from White's side, as a function of the weights.
    fn forward(&self, sample: &Sample, weights: &Weights) -> Forward {
        let sum = |start: u32, end: u32| -> [f64; 2] {
            let mut total: [f64; 2] = [0.0; 2];
            for &(index, count) in self.slice(start, end) {
                let weight: &[f64; 2] = &weights[index as usize];
                total[0] += weight[0] * count as f64;
                total[1] += weight[1] * count as f64;
            }
            total
        };

        let [mut mg, mut eg] = sum(sample.start, sample.linear_end);
        let danger: [[f64; 2]; 2] = [
            sum(sample.linear_end, sample.white_end),
            sum(sample.white_end, sample.end),
        ]
        .map(|[mg, eg]| [mg.max(0.0), eg.max(0.0)]);
        mg += (danger[BLACK][0].powi(2) - danger[WHITE][0].powi(2)) / DANGER_MG_DIV as f64;
        eg += (danger[BLACK][1] - danger[WHITE][1]) / DANGER_EG_DIV as f64;

        let phase: f64 = sample.phase as f64;
        let scale: f32 = sample.scale[if eg > 0.0 { WHITE } else { BLACK }];
        let endgame_factor: f64 = (1.0 - phase) * scale as f64;
        Forward {
            score: mg * phase + eg * endgame_factor + sample.tempo as f64,
            endgame_factor,
            danger,
        }
    }

    // Adds the gradient of the squared error of a sample and returns that error.
    fn backward(&self, sample: &Sample, weights: &Weights, k: f64, gradient: &mut Weights) -> f64 {
        let forward: Forward = self.forward(sample, weights);
        let expected: f64 = sigmoid(k * forward.score);
        let error: f64 = expected - sample.result as f64;
        let slope: f64 = 2.0 * error * expected * (1.0 - expected) * k;
        let mg: f64 = slope * sample.phase as f64;
        let eg: f64 = slope * forward.endgame_factor;

        let mut apply = |start: u32, end: u32, mg: f64, eg: f64| {
            for &(index, count) in self.slice(start, end) {
                let entry: &mut [f64; 2] = &mut gradient[index as usize];
                entry[0] += mg * count as f64;
                entry[1] += eg * count as f64;
            }
        };
        apply(sample.start, sample.linear_end, mg, eg);
        for (color, start, end, sign) in [
            (WHITE, sample.linear_end, sample.white_end, -1.0),
            (BLACK, sample.white_end, sample.end, 1.0),
        ] {
            let [units_mg, units_eg] = forward.danger[color];
            let mg: f64 = sign * mg * 2.0 * units_mg / DANGER_MG_DIV as f64;
            let eg: f64 = if units_eg > 0.0 {
                sign * eg / DANGER_EG_DIV as f64
            } else {
                0.0
            };
            apply(start, end, mg, eg);
        }

        error * error
    }

    // Mean squared error over some samples.
    fn error(&self, range: std::ops::Range<usize>, weights: &Weights, k: f64) -> f64 {
        let samples: &[Sample] = &self.samples[range];
        let threads: usize = threads();
        let total: f64 = thread::scope(|scope| {
            let workers: Vec<_> = samples
                .chunks(samples.len().div_ceil(threads).max(1))
                .map(|chunk| {
                    scope.spawn(move || {
                        chunk
                            .iter()
                            .map(|sample| {
                                let score: f64 = self.forward(sample, weights).score;
                                (sigmoid(k * score) - sample.result as f64).powi(2)
                            })
                            .sum::<f64>()
                    })
                })
                .collect();
            workers.into_iter().map(|w| w.join().unwrap()).sum()
        });
        total / samples.len() as f64
    }
}

fn threads() -> usize {
    thread::available_parallelism().map_or(1, |count| count.get())
}

fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

fn current_weights() -> Weights {
    let mut weights: Weights = Vec::with_capacity(WEIGHTS);
    // SAFETY: `Params` is `repr(C)` and made only of `Value`s
    let values: &[Value] =
        unsafe { std::slice::from_raw_parts(std::ptr::from_ref(&PARAMS).cast(), WEIGHTS) };
    weights.extend(values.iter().map(|v| [v.mg() as f64, v.eg() as f64]));
    weights
}

// Values the weights are pulled to: the mean of its table for piece-square entries, so
// that rarely visited squares stay reasonable, and the starting value for the rest.
fn priors(initial: &Weights) -> Weights {
    let mut priors: Weights = initial.clone();
    let mut start: usize = 0;
    for &(_, len, _) in LAYOUT {
        if len == 64 {
            let table: &[[f64; 2]] = &initial[start..start + len];
            let mean = |stage: usize| table.iter().map(|w| w[stage]).sum::<f64>() / len as f64;
            priors[start..start + len].fill([mean(0), mean(1)]);
        }
        start += len;
    }
    priors
}

// Scaling constant that best maps the current evaluation to game results.
fn fit_k(data: &Dataset, weights: &Weights) -> f64 {
    let (mut low, mut high) = (0.0005, 0.02);
    for _ in 0..30 {
        let third: f64 = (high - low) / 3.0;
        let (a, b) = (low + third, high - third);
        let all = 0..data.samples.len();
        if data.error(all.clone(), weights, a) < data.error(all, weights, b) {
            high = b;
        } else {
            low = a;
        }
    }
    (low + high) / 2.0
}

fn load(files: &[String]) -> Dataset {
    let mut lines: Vec<String> = Vec::new();
    for file in files {
        let text: String = fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
        lines.extend(text.lines().map(str::to_string));
    }

    // Deterministic shuffle, so that batches and the validation set are representative
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
    for i in (1..lines.len()).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        lines.swap(i, seed as usize % (i + 1));
    }

    let mut data: Dataset = Dataset::default();
    let mut table: PawnTable = PawnTable::default();
    let mut skipped: usize = 0;
    for line in &lines {
        match parse(line) {
            Some((board, result)) => data.add(&board, result, &mut table),
            None => skipped += 1,
        }
    }
    println!(
        "{} positions ({skipped} skipped), {WEIGHTS} weights",
        data.samples.len()
    );
    data
}

// Parses <fen> c9 "<result>"; (EPD) or <fen> [<score>] (Ethereal books), where the
// score is 1.0, 0.5 or 0.0 from White's side.
fn parse(line: &str) -> Option<(Board, f32)> {
    let (fen, label) = line.split_once(" c9 ").or_else(|| line.split_once(" ["))?;
    let result: f32 = match label.trim_matches(|c: char| "\"[]; \r".contains(c)) {
        "1-0" | "1.0" => 1.0,
        "0-1" | "0.0" => 0.0,
        "1/2-1/2" | "0.5" => 0.5,
        _ => return None,
    };
    // Positions with the move counters missing are accepted too
    let fen: String = if fen.split_whitespace().count() == 4 {
        format!("{fen} 0 1")
    } else {
        fen.to_string()
    };
    let board: Board = Board::from_str(&fen).ok()?;
    // The search never evaluates positions in check
    board.checkers.is_empty().then_some((board, result))
}

// Writes the weights as the source of weights.rs.
fn source(weights: &Weights) -> String {
    let current: &str = include_str!("weights.rs");
    let head: usize = current.find("= Params {").unwrap() + "= Params {".len();
    let mut out: String = current[..head].to_string();
    let format = |w: &[f64; 2]| format!("S({:.0}, {:.0})", w[0].round() + 0.0, w[1].round() + 0.0);

    out.push('\n');
    let mut start: usize = 0;
    for &(name, len, array) in LAYOUT {
        let field: &[[f64; 2]] = &weights[start..start + len];
        if array {
            out.push_str(&format!("    {name}: [\n"));
            for row in field.chunks(8) {
                let row: Vec<String> = row.iter().map(|w| format(w) + ",").collect();
                out.push_str(&format!("        {}\n", row.join(" ")));
            }
            out.push_str("    ],\n");
        } else {
            out.push_str(&format!("    {name}: {},\n", format(&field[0])));
        }
        start += len;
    }
    out.push_str("};\n");
    out
}

// Entry point of tuner.
pub fn tune(args: &[String]) {
    let mut files: Vec<String> = Vec::new();
    let mut k: Option<f64> = None;
    let mut epochs: usize = EPOCHS;
    let mut out: String = "src/eval/weights.rs".to_string();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .unwrap_or_else(|| panic!("missing value: {arg}"))
        };
        match arg.as_str() {
            "--k" => k = Some(value().parse().expect("invalid --k")),
            "--epochs" => epochs = value().parse().expect("invalid --epochs"),
            "--out" => out = value().clone(),
            _ => files.push(arg.clone()),
        }
    }

    let data: Dataset = load(&files);
    assert!(!data.samples.is_empty(), "no valid positions found");
    let mut weights: Weights = current_weights();
    let priors: Weights = priors(&weights);
    let k: f64 = k.unwrap_or_else(|| fit_k(&data, &weights));

    let held_out: usize = data.samples.len() / VALIDATION;
    let training: usize = data.samples.len() - held_out;
    let report = |label: String, weights: &Weights| {
        println!(
            "{label} training {:.6} validation {:.6}",
            data.error(0..training, weights, k),
            data.error(training..data.samples.len(), weights, k)
        );
    };
    println!("K = {k:.6}");
    report("start    ".to_string(), &weights);

    // Weights that never appear keep their value
    let mut used: Vec<bool> = vec![false; WEIGHTS];
    for &(index, _) in &data.coefficients {
        used[index as usize] = true;
    }

    // Adam
    let mut momentum: Weights = vec![[0.0; 2]; WEIGHTS];
    let mut velocity: Weights = vec![[0.0; 2]; WEIGHTS];
    let mut step: i32 = 0;
    for epoch in 1..=epochs {
        let progress: f64 = (epoch - 1) as f64 / epochs as f64;
        let rate: f64 = LEARNING_RATE * 0.02_f64.powf(progress);

        for batch in data.samples[..training].chunks(BATCH) {
            let gradients: Vec<Weights> = thread::scope(|scope| {
                let workers: Vec<_> = batch
                    .chunks(batch.len().div_ceil(threads()))
                    .map(|chunk| {
                        let (data, weights) = (&data, &weights);
                        scope.spawn(move || {
                            let mut gradient: Weights = vec![[0.0; 2]; WEIGHTS];
                            for sample in chunk {
                                data.backward(sample, weights, k, &mut gradient);
                            }
                            gradient
                        })
                    })
                    .collect();
                workers.into_iter().map(|w| w.join().unwrap()).collect()
            });

            step += 1;
            for index in (0..WEIGHTS).filter(|&index| used[index]) {
                for stage in 0..2 {
                    let sum: f64 = gradients.iter().map(|g| g[index][stage]).sum();
                    let weight: &mut f64 = &mut weights[index][stage];
                    let slope: f64 = sum / batch.len() as f64
                        + 2.0 * REGULARIZATION * (*weight - priors[index][stage]);

                    let m: &mut f64 = &mut momentum[index][stage];
                    let v: &mut f64 = &mut velocity[index][stage];
                    *m = 0.9 * *m + 0.1 * slope;
                    *v = 0.999 * *v + 0.001 * slope * slope;
                    let m: f64 = *m / (1.0 - 0.9_f64.powi(step));
                    let v: f64 = *v / (1.0 - 0.999_f64.powi(step));
                    *weight -= rate * m / (v.sqrt() + 1e-10);
                }
            }
        }

        if epoch % 5 == 0 || epoch == epochs {
            report(format!("epoch {epoch:3}"), &weights);
        }
    }

    fs::write(&out, source(&weights)).unwrap_or_else(|e| panic!("{out}: {e}"));
    println!("Weights written to {out}");
}

#[cfg(test)]
mod test {
    use super::{Dataset, current_weights, source};
    use crate::eval::{PawnTable, evaluate, test::FENS};
    use laura_core::{Board, Color};
    use std::str::FromStr;

    // The traced coefficients must rebuild the engine's evaluation.
    #[test]
    fn trace_matches_evaluation() {
        let weights = current_weights();
        for fen in FENS {
            let board: Board = Board::from_str(fen).unwrap();
            let mut data: Dataset = Dataset::default();
            data.add(&board, 0.5, &mut PawnTable::default());
            let traced: f64 = data.forward(&data.samples[0], &weights).score;

            let relative: i32 = evaluate(&board, 0, &mut PawnTable::default());
            let white: i32 = match board.side {
                Color::White => relative,
                Color::Black => -relative,
            };
            // The engine rounds each division down to an integer
            assert!(
                (traced - white as f64).abs() <= 3.0,
                "{fen}: {traced} {white}"
            );
        }
    }

    // Writing the current weights reproduces weights.rs.
    #[test]
    fn source_round_trip() {
        assert_eq!(source(&current_weights()), include_str!("weights.rs"));
    }
}
