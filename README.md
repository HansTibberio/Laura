<div  align="center">

![logo](logo.png)

</div>

# <div align="center">Laura</div>

<div align="center">

[![Build][build-badge]][build-link]
[![Release][release-badge]][release-link]
[![License][license-badge]][license-link]

</div>

**Laura** is a multi-threaded, [UCI][uci-link]-compatible chess engine written in Rust, built on top of [laura_core][laura_core-link], a dedicated high-performance move generation library developed as a separate project.

## Installation & Compilation

You have two main options to install and run **Laura**:

### 1. Compile from Source

To build **Laura** optimized for your machine, ensure you have [Rust][rust-link] installed, then clone the repository:

``` bash
git clone https://github.com/HansTibberio/Laura.git
cd Laura
```

Linux/macOS/Git Bash/WSL

``` bash
RUSTFLAGS="-C target-cpu=native" cargo build --release
```

Windows PowerShell

``` bash
$env:RUSTFLAGS="-C target-cpu=native"
cargo build --release
```

For even better performance on supported CPUs, enable the `bmi2` feature:

``` bash
cargo build --release --features bmi2
```

### 2. Download Precompiled Binary

You can also download a precompiled binary from the [Releases][release-link] section. Just choose the version that matches your system and run the binary directly.

For **Android**, use the `android-arm64-v8a` binary (64-bit devices only). It is a UCI engine, not an app, so you need a chess GUI that supports external engines. In DroidFish, for example, copy the binary to the `DroidFish/uci` folder and select it from the app.

## Features

### Board Representation & Move Generation

-   High-performance legal move generation via **laura_core** (Black Magic / PEXT bitboards)
-   Staged move generation (tactical moves first, quiet moves only when needed)

### Search

-   Fail-soft negamax with alpha-beta pruning
-   Principal Variation Search (PVS)
-   Iterative deepening
-   Aspiration windows with progressive widening and depth reduction on fail-high
-   Quiescence search (with check evasions)
-   Check extensions (PV nodes at the horizon)
-   Singular Extensions:
    -   Double extensions (limited per search path)
    -   Multi-cut pruning
    -   Negative extensions
-   Internal Iterative Reductions (IIR)
-   Mate distance pruning
-   Search stack with per-ply static evaluation and move history
-   *Improving* heuristic (static eval compared against 2 and 4 plies back)
-   Static evaluation adjusted by the TT and by correction histories:
    -   Pawn structure
    -   Non-pawn material (one table per side)
    -   Minor pieces
    -   Major pieces
    -   Continuation (2 and 4 plies)
-   Draw detection: fifty-move rule, repetitions and insufficient material

### Pruning & Reductions

-   Reverse Futility Pruning (RFP, *improving*-aware)
-   Razoring
-   Null Move Pruning (NMP, depth-adaptive reduction with zugzwang guard)
-   Futility Pruning
-   Late Move Pruning (LMP)
-   History Leaf Pruning (depth-based margin, *improving*-aware)
-   SEE pruning for quiet moves and captures
-   Late Move Reductions (LMR) in fractional plies, with separate logarithmic tables for quiet and tactical moves:
    -   Quiet moves adjusted by PV / cut-node status, TT-PV, *improving* flag, checks given, tactical TT move and quiet history score
    -   Tactical moves adjusted by capture history
    -   Deeper / shallower re-searches after a reduced fail-high
-   Quiescence search pruning:
    -   Delta pruning
    -   SEE pruning

### Move Ordering

-   Staged move picker:
    -   TT move
    -   Good captures (MVV + capture history, lazy SEE)
    -   Killer moves (2 slots)
    -   Countermove
    -   Quiets (butterfly, continuation and pawn history + safe check bonus)
    -   Bad captures
-   History heuristics with gravity:
    -   Butterfly history, indexed by threats on the origin and destination squares
    -   Capture history
    -   Continuation history (1, 2 and 4 plies)
    -   Pawn history, indexed by pawn structure
-   Static Exchange Evaluation (SEE)

### Evaluation

-   Hand-crafted, tapered evaluation (midgame / endgame phase interpolation), split by term in `src/eval/`
-   Material and piece-square tables
-   Pawn structure: passed, isolated, doubled, backward, weak unopposed, connected/phalanx and central pawns
-   Passed pawns: blockade, safety of the path, king distances and rook support
-   Safe mobility (knights, bishops, rooks, queens), limited by pins and enemy pawns
-   Outposts (knights, bishops, rooks), bad bishops, long diagonals and trapped rooks
-   Bishop pair
-   Rooks on open / semi-open files, on the 7th rank and on the queen's file
-   King safety: pawn shelter and storms, and non-linear king danger (attackers, weak squares, safe checks)
-   Threats: attacks by pawns, minors, rooks and king, hanging pieces, pawn pushes and queen attacks
-   Space, restriction of enemy moves, and piece values that depend on how closed the position is
-   Endgame scaling (opposite-colored bishops, few or no pawns)
-   Per-thread pawn hash table
-   Tempo bonus
-   Evaluation weights tuned using 7.15 M positions from the `lichess-big3-resolved` dataset
-   Built-in Texel tuner: `cargo run --release --features tune -- tune <file.epd>...`

### Transposition Table

-   Lockless, shared across threads
-   32-byte buckets with 3 compact 10-byte entries
-   Age- and depth-aware replacement policy
-   Stores static evaluation and PV-node flag
-   Best move preserved on fail-low updates
-   Memory prefetching
-   Multithreaded clearing

### Parallelism & Time Management

-   Lazy SMP (multithreaded search) with staggered start depths
-   Best-move selection by voting among threads at the deepest completed iteration
-   Soft / hard time limits with configurable move overhead
-   Soft limit scaled by best-move stability and the fraction of root nodes spent on the best move
-   Supports `depth`, `nodes`, `movetime`, `wtime/btime/winc/binc`, `movestogo` and `infinite`

## UCI Interface

| Option          | Type   | Default | Range        | Description                                                    |
|-----------------|--------|---------|--------------|----------------------------------------------------------------|
| `Hash`          | spin   | 16      | 1 to 1048576 | Transposition table size in MB                                 |
| `Threads`       | spin   | 1       | 1 to 512     | Number of search threads                                       |
| `Clear Hash`    | button | -       | -            | Clears the transposition table and all history tables          |
| `Move Overhead` | spin   | 50      | 0 to 5000    | Time reserved for communication lag, in milliseconds           |
| `UCI_ShowWDL`   | check  | false   | -            | Adds win/draw/loss probabilities to the `info` output          |
| `Normalize`     | check  | true    | -            | Reports normalized scores (100 cp = 50 % win probability)      |

-   Win/Draw/Loss (WDL) model based on material count
-   Extra commands: `bench` (OpenBench compatible), `perft`, `dperft` (divided perft), `eval`, `print`

## Acknowledgements

Laura would not exist without the open-source chess programming community. Special thanks to:

### Engines & Libraries

-   [Carp][carp-link] by Andrea Sgobbi: the main reference for Laura since the beginning. The SEE and several parts of **laura_core** (board, make move and castling rights) are based on it.
-   [Belette][belette-link] by Vincent Bab: the legal move generator of **laura_core** is adapted from its own.
-   [Cozy Chess][cozy-link] by analog-hors: PEXT bitboards and en passant generation in **laura_core**.
-   [Pleco][pleco-link]: the move list structure of **laura_core**.
-   [Stockfish][stockfish-link]: game phase calculation, the approach behind the WDL model, and countless ideas shared with the whole community.
-   [Ethereal][ethereal-link] by Andrew Grant: the `bench` positions.
-   [Leorik][leorik-link] by Thomas Jahn: the SEE test suite.

### Data & Knowledge

-   Volker Annuss and Niklas Fiekas, for publishing the [black magic numbers][magics-link] used in **laura_core**.
-   Ronald Friederich, for the [PeSTO][pesto-link] piece-square tables, the starting point of Laura's tuned evaluation.
-   Alexandru Moșoi, author of [Zurichess][zurichess-link], for the `quiet-labeled.v7.epd` dataset.
-   The [Chess Programming Wiki][cpw-link] and the [TalkChess][talkchess-link] forum.

### Testing

-   [fastchess][fastchess-link], used to run every SPRT test.
-   Stefan Pohl, for the [UHO][uho-link] opening concept, and the Stockfish team for the [book][books-link] used in testing.

## License

This project is licensed under **GPLv3**. See the [LICENSE][license-link] file for details.

[build-link]:https://github.com/HansTibberio/Laura/actions/workflows/build.yml
[build-badge]:https://img.shields.io/github/actions/workflow/status/HansTibberio/Laura/build.yml
[license-link]:https://github.com/hanstibberio/Laura/blob/master/LICENSE
[license-badge]:https://img.shields.io/github/license/hanstibberio/laura?label=license&color=success
[release-link]:https://github.com/HansTibberio/Laura/releases/latest
[release-badge]:https://img.shields.io/github/v/release/HansTibberio/Laura?label=official%20release

[uci-link]:https://en.wikipedia.org/wiki/Universal_Chess_Interface
[rust-link]:https://www.rust-lang.org/
[laura_core-link]:https://github.com/HansTibberio/laura_core

[carp-link]:https://github.com/dede1751/carp
[belette-link]:https://github.com/vincentbab/Belette
[cozy-link]:https://github.com/analog-hors/cozy-chess
[pleco-link]:https://github.com/pleco-rs/Pleco
[stockfish-link]:https://github.com/official-stockfish/Stockfish
[ethereal-link]:https://github.com/AndyGrant/Ethereal
[leorik-link]:https://github.com/lithander/Leorik
[magics-link]:https://www.talkchess.com/forum/viewtopic.php?p=726160
[pesto-link]:https://www.chessprogramming.org/PeSTO%27s_Evaluation_Function
[zurichess-link]:https://bitbucket.org/zurichess/zurichess
[cpw-link]:https://www.chessprogramming.org/
[talkchess-link]:https://talkchess.com/
[fastchess-link]:https://github.com/Disservin/fastchess
[uho-link]:https://www.sp-cc.de/unbalanced-human-openings.htm
[books-link]:https://github.com/official-stockfish/books
