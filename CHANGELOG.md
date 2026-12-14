# Changelog

All notable changes to this crate will be documented in this file.

## [0.3.0] — 2026-12-13

Every method returns the same words as in 0.2.2. The `bounded` signature changes, so callers must update.

- Changed: `bounded` takes `n: NonZeroU32` instead of `u32`. It no longer panics: the type rules out `n == 0`. Build the bound with `NonZeroU32::new(n)`, which returns `None` for 0.
- Faster: `fill_u32` and `fill_bytes` on `wasm32` with `simd128` run 4 lanes instead of 8: 4.35 to 3.66 ns per word under wasmtime, 4.84 to 4.11 under V8 (Node 22), one core at 2.2 GHz. The default `wasm32` build, without `simd128`, is still faster under V8 (3.14).
- Docs: the README has a section on choosing the fastest options (buffer sizes, parallel streams, `seek`, AVX2 on x86_64, `simd128` on wasm32).

## [0.2.2] — 2026-12-06

Every method returns the same words as in 0.2.1, except `SeedableRng::seed_from_u64`.

- Changed: `SeedableRng::seed_from_u64(s)` (feature `rand_core`) is `Philox::from_u64_seed(s)`: key SplitMix64 of `s`, counter 0. It used `rand_core`'s default, a PCG32 fill of all 24 seed bytes, so its output stream changes for callers of `seed_from_u64`.
- Faster: `fill_u32` and `fill_bytes` on x86_64 builds without AVX2 (the default target) take the low half of each Philox multiply from the 64-bit product instead of a 32-bit vector multiply, which SSE2 lacks. The bulk fill is about 1.5× faster (2.31 to 1.54 ns per word on one core at 2.2 GHz). Other targets, and x86_64 builds with AVX2, keep the 32-bit multiply.
- Faster: `next_u32` is always inlined on native targets, with the block computation in a separate function. Per-word draws (`next_u32`, `next_u64`, `bounded`, the `rand_core` methods) are about 19% faster on x86_64 and Apple M4. wasm32 keeps plain `#[inline]`.
- Added: `Philox::fill_u32_inline`, `fill_u32` marked always-inline, for callers that pick CPU features at runtime. Inside code compiled with AVX2 on x86_64 (for example a `pulp` dispatch body) it is about 1.4× faster than `fill_u32`. Elsewhere use `fill_u32`.
- Changed: `bounded(0)` panics in all builds. It panicked only in debug builds and returned 0 in release builds, a value outside the empty range.
- Added: `examples/bench.rs`, a throughput benchmark of `next_u32`, `next_u64`, `fill_u32` and seek-then-read (`cargo run --release --example bench`).
- Docs: the README's speedup figures are re-measured. The docs state that the counter wraps mod 2¹²⁸ (a `from_u64_seed_stream` stream read past its 2⁶⁴ blocks runs into the next stream) and that the `u32_to_unit_f32` floor and cap are exact.
- CI also runs the test suite on `wasm32` with `simd128`, which builds the 8-lane bulk kernel.
