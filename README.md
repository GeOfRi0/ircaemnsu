<p align="center">
<img src="assets/logo.png" alt="ircaemnsu logo" width="220">
</p>

<h1 align="center">ircaemnsu</h1>

<p align="center">
<a href="https://github.com/GeOfRi0/ircaemnsu/releases/tag/v0.11.1"><img src="assets/release.svg" alt="Pre-release v0.11.1"></a>
<a href="https://github.com/GeOfRi0/ircaemnsu/actions"><img src="assets/build.svg" alt="Build Status"></a>
<a href="https://www.rust-lang.org/"><img src="assets/rust.svg" alt="Rust"></a>
<a href="Cargo.toml"><img src="assets/deps.svg" alt="No runtime crate dependencies"></a>
<a href="LICENSE"><img src="assets/license.svg" alt="AGPL-3.0 License"></a>
<a href="https://lichess.org/@/ircaemnsu"><img src="assets/lichess.svg" alt="Lichess Bot"></a>
</p>

## Getting started

ircaemnsu is a UCI chess engine written in Rust. You can [play the bot on Lichess](https://lichess.org/@/ircaemnsu) or install the engine in a UCI chess GUI.

Download a Windows executable from the [v0.11.1 pre-release](https://github.com/GeOfRi0/ircaemnsu/releases/tag/v0.11.1) and select it in your GUI. The executable includes the NNUE weights.

| Windows x64 build | CPU target |
| --- | --- |
| Modern | x86-64-v2 |
| AVX2 | x86-64-v3 |

For development builds, open [Windows builds](https://github.com/GeOfRi0/ircaemnsu/actions/workflows/release.yml), select a successful run, and download its artifact. Each push builds both executables and a SHA-256 checksum file.

## Architecture

### Evaluation (NNUE)
- **Topology:** `(768x10 -> 1024)x2 -> 1x8` SCReLU perspective network with 10 mirrored king buckets (`ChessBucketsMirrored`) and 8 material-count output buckets
- **Inference:** Finny tables for king-bucket refreshes, AVX2 accumulator updates on supported builds, and an SSE2 output path on x86-64 without AVX2
- **Caching:** Raw static evaluation stored in the transposition table to skip redundant forward passes on TT hits
- **Training:** Trained from scratch with [Bullet](https://github.com/jw1912/bullet) on public open-source data

### Search
- **Core:** Iterative deepening, aspiration windows, and Principal Variation Search (PVS) with a lockless 4-way transposition table and Lazy SMP
- **Move Ordering:** Staged `MovePicker` combining TT move priority, MVV-LVA with capture history, SEE good/bad capture separation, promotions, killer moves, 1-ply/2-ply continuation history, and pawn/non-pawn/continuation correction history
- **Pruning & Extensions:** Null Move Pruning, Late Move Reductions, Late Move Pruning (with improving heuristic), Reverse Futility Pruning, razoring, futility/SEE/history pruning, ProbCut, singular extensions (with multi-cut), and check extensions
- **Time Management:** Node-based soft/hard time allocation with configurable `Move Overhead`

## Testing & Verification

Run `cargo test --release --locked` for unit tests and `ircaemnsu bench` for the 18-position benchmark. The expected node count for v0.11.1 is `626050`. The Windows workflow compares moves, scores and node counts across both builds and checks each executable for the exact bytes of the network.

## Building from Source

Use stable Rust. Keep `ircaemnsu_v010_1024_kb10_b8.bin` at the repository root during compilation. Windows builds use `winresource` for the icon. The commands below target the local CPU.

**Linux / macOS:**
```bash
RUSTFLAGS="-C target-cpu=native" cargo build --release --locked
```

**Windows (PowerShell):**
```powershell
$env:RUSTFLAGS = "-C target-cpu=native"
cargo build --release --locked
```

The resulting standalone binary is written to `target/release/ircaemnsu` (`ircaemnsu.exe` on Windows).

## Usage & UCI Options

`ircaemnsu` supports the standard UCI protocol and works with Cute Chess, Arena, BanksiaGUI, En Croissant, `fastchess`, and `cutechess-cli`.

| Option | Type | Description |
| :--- | :--- | :--- |
| `Hash` | Spin | Transposition table size in MB |
| `Threads` | Spin | Number of Lazy SMP search threads |
| `Move Overhead` | Spin | Safety margin in ms to avoid time forfeits |

## License

`ircaemnsu` — including its source code and embedded NNUE weights — is licensed under the **GNU Affero General Public License v3.0 (AGPL-3.0)**. See [LICENSE](LICENSE) for the full text.
