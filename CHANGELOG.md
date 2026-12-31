# Changelog

## [0.11.3] - Pre-release

- Combine AVX2 accumulator updates and SCReLU evaluation for single-piece moves and captures when both parent perspectives are available and the king buckets and mirrors stay unchanged.
- Check the fused calculation against a full accumulator refresh and a scalar output calculation across all eight output buckets.

## [0.11.2] - Pre-release

- Prefetch transposition table buckets on x86-64 while checking for terminal positions. The search still probes the table at the effective depth after check extensions.
- Build and test static Linux ARM64 binaries with the embedded network on every push.

## [0.11.1] - Pre-release

- Check for stalemate and the fifty-move rule before pruning. Keep repetitions across null moves separate.
- Account for legal en passant captures in position keys and pinned recaptures in static exchange evaluation.
- Track promotion choices separately at the root and enforce a shared node limit across search threads.
- Use SSE2 for the NNUE output layer on x86-64 builds without AVX2. The embedded network is unchanged.
- Build and test both Windows executables on every push. Verify the embedded network and compare bench results across builds.

## [0.11.0] - 2026-12-20
### Added
- Extended Futility Pruning (`FP_MAX_DEPTH = 6`) validated via SPRT (+9.20 Elo / +17.44 nElo over 2908 games).
- Windows executable icon and version metadata via `winresource` (`build.rs`).
- Automated Windows CI builds (`x86-64-v3` AVX2 and `x86-64-v2` Modern) via GitHub Actions.

### Changed
- Refined Cut-Node LMR, Quiet History Pruning, Singular Multi-Cut, and 4-layer Correction History.
- Verified deterministic benchmark (`575937` nodes).

## [0.10.2]
### Added
- `1024x10` mirrored king-bucket NNUE evaluation with 8 output buckets and AVX2 Finny Table refreshes.
- Staged `MovePicker`, Continuation History (`1-ply` / `2-ply`), and Transposition Table `raw_eval` caching.
