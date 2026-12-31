# SPRT results

Each release of Laura is tested against the previous one with [fastchess](https://github.com/Disservin/fastchess), at short (STC) and long (LTC) time control. The commands are in [commands.md](commands.md).

## Summary

| Version | Base | Elo STC (10+0.1) | Elo LTC (60+0.6) |
|:--------|:-----|-------------:|-------------:|
| [v10.0.0](#laura-v1000) | v9.0.0 | +313.02 ± 38.47 | +318.35 ± 36.93 |
| [v9.0.0](#laura-v900) | v8.0.0 | +235.31 ± 36.46 | +213.37 ± 33.46 |
| [v8.0.0](#laura-v800) | v7.0.0 | +182.29 ± 24.54 | +166.53 ± 23.71 |
| [v7.0.0](#laura-v700) | v6.0.0 | +149.12 ± 24.11 | +162.99 ± 21.85 |
| [v6.0.0](#laura-v600) | v5.0.0 | +94.24 ± 21.15 | +110.86 ± 20.79 |
| [v5.0.0](#laura-v500) | v4.0.0 | +315.35 ± 48.08 | +392.56 ± 62.78 |
| [v4.0.0](#laura-v400) | v3.0.0 | +226.64 ± 35.05 | +239.40 ± 35.25 |
| [v3.0.0](#laura-v300) | v2.0.0 | +166.95 ± 25.11 | +189.75 ± 24.35 |
| [v2.0.0](#laura-v200) | v1.1.0 | +150.56 ± 25.07 | +137.97 ± 25.99 |

## Laura v10.0.0

**Base**: Laura v9.0.0  
**New**: Laura v10.0.0

### STC (10+0.1, 1t, 16MB, UHO_Lichess_4852_v1.epd):

```
Elo: 313.02 +/- 38.47, nElo: 492.44 +/- 36.61
LOS: 100.00 %, DrawRatio: 11.56 %, PairsRatio: 152.00
Games: 346, Wins: 262, Losses: 14, Draws: 70, Points: 297.0 (85.84 %)
Ptnml(0-2): [0, 1, 20, 55, 97], WL/DD Ratio: 1.86
LLR: 2.95 (100.1%) (-2.94, 2.94) [0.00, 5.00]
```

### LTC (60+0.6, 1t, 128MB, UHO_Lichess_4852_v1.epd):

```
Elo: 318.35 +/- 36.93, nElo: 527.93 +/- 36.50
LOS: 100.00 %, DrawRatio: 6.90 %, PairsRatio: 161.00
Games: 348, Wins: 258, Losses: 6, Draws: 84, Points: 300.0 (86.21 %)
Ptnml(0-2): [1, 0, 12, 68, 93], WL/DD Ratio: 0.50
LLR: 2.96 (100.4%) (-2.94, 2.94) [0.00, 5.00]
```

## Laura v9.0.0

**Base**: Laura v8.0.0  
**New**: Laura v9.0.0

### STC (10+0.1, 1t, 16MB, UHO_Lichess_4852_v1.epd):

```
Elo: 235.31 +/- 36.46, nElo: 299.35 +/- 34.48
LOS: 100.00 %, DrawRatio: 19.49 %, PairsRatio: 13.27
Games: 390, Wins: 278, Losses: 48, Draws: 64, Points: 310.0 (79.49 %)
Ptnml(0-2): [2, 9, 38, 49, 97], WL/DD Ratio: 11.67
LLR: 2.96 (100.4%) (-2.94, 2.94) [0.00, 5.00]
```

### LTC (60+0.6, 1t, 128MB, UHO_Lichess_4852_v1.epd):

```
Elo: 213.37 +/- 33.46, nElo: 276.26 +/- 33.88
LOS: 100.00 %, DrawRatio: 28.22 %, PairsRatio: 17.12
Games: 404, Wins: 276, Losses: 55, Draws: 73, Points: 312.5 (77.35 %)
Ptnml(0-2): [2, 6, 57, 43, 94], WL/DD Ratio: 3.75
LLR: 2.95 (100.1%) (-2.94, 2.94) [0.00, 5.00]
```

## Laura v8.0.0

**Base**: Laura v7.0.0  
**New**: Laura v8.0.0

### STC (10+0.1, 1t, 16MB, UHO_Lichess_4852_v1.epd):

```
Elo: 182.29 +/- 24.54, nElo: 292.70 +/- 32.92
LOS: 100.00 %, DrawRatio: 24.77 %, PairsRatio: 25.83
Games: 428, Wins: 239, Losses: 33, Draws: 156, Points: 317.0 (74.07 %)
Ptnml(0-2): [1, 5, 53, 97, 58], WL/DD Ratio: 0.96
LLR: 2.95 (100.3%) (-2.94, 2.94) [0.00, 5.00]
```

### LTC (60+0.6, 1t, 128MB, UHO_Lichess_4852_v1.epd):

```
Elo: 166.53 +/- 23.71, nElo: 264.59 +/- 32.39
LOS: 100.00 %, DrawRatio: 26.70 %, PairsRatio: 15.20
Games: 442, Wins: 238, Losses: 41, Draws: 163, Points: 319.5 (72.29 %)
Ptnml(0-2): [0, 10, 59, 97, 55], WL/DD Ratio: 1.11
LLR: 2.96 (100.6%) (-2.94, 2.94) [0.00, 5.00]
```

## Laura v7.0.0

**Base**: Laura v6.0.0  
**New**: Laura v7.0.0

### STC (10+0.1, 1t, 16MB, UHO_Lichess_4852_v1.epd):

```
Elo: 149.12 +/- 24.11, nElo: 219.06 +/- 31.34
LOS: 100.00 %, DrawRatio: 27.12 %, PairsRatio: 8.56
Games: 472, Wins: 248, Losses: 57, Draws: 167, Points: 331.5 (70.23 %)
Ptnml(0-2): [2, 16, 64, 97, 57], WL/DD Ratio: 1.37
LLR: 2.95 (100.0%) (-2.94, 2.94) [0.00, 5.00]
```

### LTC (60+0.6, 1t, 128MB, UHO_Lichess_4852_v1.epd):

```
Elo: 162.99 +/- 21.85, nElo: 277.42 +/- 32.17
LOS: 100.00 %, DrawRatio: 23.66 %, PairsRatio: 18.00
Games: 448, Wins: 231, Losses: 35, Draws: 182, Points: 322.0 (71.88 %)
Ptnml(0-2): [1, 8, 53, 118, 44], WL/DD Ratio: 0.89
LLR: 2.94 (100.0%) (-2.94, 2.94) [0.00, 5.00]
```

## Laura v6.0.0

**Base**: Laura v5.0.0  
**New**: Laura v6.0.0

### STC (10+0.1, 1t, 16MB, UHO_4060_v4.epd):

```
Elo: 94.24 +/- 21.15, nElo: 122.67 +/- 26.19
LOS: 100.00 %, DrawRatio: 32.25 %, PairsRatio: 3.32
Games: 676, Wins: 307, Losses: 128, Draws: 241, Points: 427.5 (63.24 %)
Ptnml(0-2): [13, 40, 109, 107, 69], WL/DD Ratio: 1.32
LLR: 2.95 (100.3%) (-2.94, 2.94) [0.00, 5.00]
```

### LTC (60+0.6, 1t, 128MB, UHO_4060_v4.epd):

```
Elo: 110.86 +/- 20.79, nElo: 165.21 +/- 28.93
LOS: 100.00 %, DrawRatio: 30.69 %, PairsRatio: 5.00
Games: 554, Wins: 254, Losses: 83, Draws: 217, Points: 362.5 (65.43 %)
Ptnml(0-2): [3, 29, 85, 114, 46], WL/DD Ratio: 1.30
LLR: 2.95 (100.1%) (-2.94, 2.94) [0.00, 5.00]
```

## Laura v5.0.0

**Base**: Laura v4.0.0  
**New**: Laura v5.0.0

### STC (10+0.1, 1t, 16MB, UHO_4060_v4.epd):

```
Elo: 315.35 +/- 48.08, nElo: 399.66 +/- 36.40
LOS: 100.00 %, DrawRatio: 14.86 %, PairsRatio: 23.83
Games: 350, Wins: 285, Losses: 33, Draws: 32, Points: 301.0 (86.00 %)
Ptnml(0-2): [1, 5, 26, 27, 116], WL/DD Ratio: inf
LLR: 2.96 (100.7%) (-2.94, 2.94) [0.00, 5.00]
```

### LTC (60+0.6, 1t, 128MB, UHO_4060_v4.epd):

```
Elo: 392.56 +/- 62.78, nElo: 508.87 +/- 37.60
LOS: 100.00 %, DrawRatio: 9.76 %, PairsRatio: 36.00
Games: 328, Wins: 286, Losses: 20, Draws: 22, Points: 297.0 (90.55 %)
Ptnml(0-2): [1, 3, 16, 17, 127], WL/DD Ratio: 15.00
LLR: 2.95 (100.2%) (-2.94, 2.94) [0.00, 5.00]
```

## Laura v4.0.0

**Base**: Laura v3.0.0  
**New**: Laura v4.0.0

### STC (10+0.1, 1t, 16MB, UHO_4060_v4.epd):

```
Elo: 226.64 +/- 35.05, nElo: 291.58 +/- 34.22
LOS: 100.00 %, DrawRatio: 19.19 %, PairsRatio: 12.33
Games: 396, Wins: 266, Losses: 39, Draws: 91, Points: 311.5 (78.66 %)
Ptnml(0-2): [2, 10, 38, 55, 93], WL/DD Ratio: 1.92
LLR: 2.96 (100.5%) (-2.94, 2.94) [0.00, 5.00]
```

### LTC (60+0.6, 1t, 128MB, UHO_4060_v4.epd):

```
Elo: 239.40 +/- 35.25, nElo: 322.08 +/- 34.93
LOS: 100.00 %, DrawRatio: 14.74 %, PairsRatio: 12.50
Games: 380, Wins: 261, Losses: 34, Draws: 85, Points: 303.5 (79.87 %)
Ptnml(0-2): [0, 12, 28, 61, 89], WL/DD Ratio: 3.67
LLR: 2.95 (100.3%) (-2.94, 2.94) [0.00, 5.00]
```

## Laura v3.0.0

**Base**: Laura v2.0.0  
**New**: Laura v3.0.0

### STC (10+0.1, 1t, 16MB, UHO_4060_v4.epd):

```
Elo: 166.95 +/- 25.11, nElo: 248.54 +/- 32.10
LOS: 100.00 %, DrawRatio: 23.56 %, PairsRatio: 11.29
Games: 450, Wins: 240, Losses: 39, Draws: 171, Points: 325.5 (72.33 %)
Ptnml(0-2): [2, 12, 53, 99, 59], WL/DD Ratio: 0.77
LLR: 2.96 (100.5%) (-2.94, 2.94) [0.00, 5.00]
```

### LTC (60+0.6, 1t, 128MB, UHO_4060_v4.epd):

```
Elo: 189.75 +/- 24.35, nElo: 314.41 +/- 33.23
LOS: 100.00 %, DrawRatio: 19.05 %, PairsRatio: 23.29
Games: 420, Wins: 234, Losses: 25, Draws: 161, Points: 314.5 (74.88 %)
Ptnml(0-2): [1, 6, 40, 109, 54], WL/DD Ratio: 0.74
LLR: 2.95 (100.1%) (-2.94, 2.94) [0.00, 5.00]
```

## Laura v2.0.0

**Base**: Laura v1.1.0  
**New**: Laura v2.0.0

### STC (10+0.1, 1t, 16MB, UHO_4060_v4.epd):

```
Elo: 150.56 +/- 25.07, nElo: 214.19 +/- 31.48
LOS: 100.00 %, DrawRatio: 27.78 %, PairsRatio: 7.45
Games: 468, Wins: 242, Losses: 51, Draws: 175, Points: 329.5 (70.41 %)
Ptnml(0-2): [1, 19, 65, 86, 63], WL/DD Ratio: 0.86
LLR: 2.96 (100.6%) (-2.94, 2.94) [0.00, 5.00]
```

### LTC (60+0.6, 1t, 128MB, UHO_4060_v4.epd):

```
Elo: 137.97 +/- 25.99, nElo: 178.61 +/- 30.27
LOS: 100.00 %, DrawRatio: 25.30 %, PairsRatio: 4.73
Games: 506, Wins: 267, Losses: 76, Draws: 163, Points: 348.5 (68.87 %)
Ptnml(0-2): [4, 29, 64, 84, 72], WL/DD Ratio: 1.56
LLR: 2.96 (100.4%) (-2.94, 2.94) [0.00, 5.00]
```
