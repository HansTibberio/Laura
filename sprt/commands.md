# SPRT commands

Tests are run with [fastchess](https://github.com/Disservin/fastchess) and the `UHO_Lichess_4852_v1.epd` book from [official-stockfish/books](https://github.com/official-stockfish/books). Replace `new.exe` and `base.exe` with the binaries to compare. The results of each release are in [results.md](results.md).

## STC

```bash
./fastchess.exe -engine cmd=new.exe name=New option.Threads=1 option.Hash=16 -engine cmd=base.exe name=Base option.Threads=1 option.Hash=16 -openings file=UHO_Lichess_4852_v1.epd format=epd order=random -each tc=10+0.1 -resign movecount=5 score=1000 -draw movenumber=40 movecount=10 score=20 -sprt elo0=0 elo1=5 alpha=0.05 beta=0.05 -rounds 6000 -concurrency 8 -pgnout notation=san file=./games/stc.pgn -recover
```

## LTC

```bash
./fastchess.exe -engine cmd=new.exe name=New option.Threads=1 option.Hash=128 -engine cmd=base.exe name=Base option.Threads=1 option.Hash=128 -openings file=UHO_Lichess_4852_v1.epd format=epd order=random -each tc=60+0.6 -resign movecount=5 score=1000 -draw movenumber=40 movecount=10 score=20 -sprt elo0=0 elo1=5 alpha=0.05 beta=0.05 -rounds 6000 -concurrency 8 -pgnout notation=san file=./games/ltc.pgn -recover
```

## Settings

| Setting | STC | LTC |
|:--------|:----|:----|
| Time control | 10+0.1 | 60+0.6 |
| Hash | 16 MB | 128 MB |
| Threads | 1 | 1 |
| SPRT bounds | [0, 5], α = β = 0.05 | [0, 5], α = β = 0.05 |
| Maximum games | 12000 (6000 rounds) | 12000 (6000 rounds) |
| Resign | 5 moves at 1000 cp or more | 5 moves at 1000 cp or more |
| Draw | from move 40, 10 moves within 20 cp | from move 40, 10 moves within 20 cp |
