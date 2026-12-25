# Changelog

All notable changes to this crate will be documented in this file.

## [0.3.2] — 2026-12-25

Every method returns the same words as in 0.3.1. The library code and the public API are unchanged.

- Tests: literal output words of `from_u64_seed`, `from_u64_seed_stream` and `bounded` are pinned, computed with a separate implementation.
- CI: a release publishes only after the full CI run passes and the tag matches the version in `Cargo.toml`. The publish job's actions are pinned to commit SHAs, and the job no longer builds the crate. Workflow tokens are read-only by default. The licence, source and ban checks now block.

## [0.3.1] — 2026-12-18

Every method returns the same words as in 0.3.0. Times below: one P-core of an Intel Core Ultra 7 265H at 2.2 GHz; `wasm32` under wasmtime and Node 22.

- Faster: `next_u32` buffers one step of the multi-block kernel (64 words on x86_64, 16 on `wasm32` with `simd128`, 8 on default `wasm32`) instead of one four-word block. The first 8 refills after `new` or `seek` still compute one block each. A `next_u32` loop goes from 3.52 to 2.07 ns per word and `next_u64` from 7.29 to 4.64 ns; opening a stream and reading 256 words from 924 to 617 ns, 4096 words from 14.5 to 7.8 µs. Under wasmtime `next_u32` is 23% faster in the default build and 39% faster with `simd128`.
- Faster: a refill no longer stalls the CPU on store forwarding. The block came back through a stack copy that was read with one 16-byte load right after four 4-byte stores, about 35 cycles on x86_64 each time `next_u32` was reached through `&mut` from code that is not fully inlined.
- Faster: `fill_u32` and `fill_bytes` copy the words already buffered by `next_u32` in one slice copy instead of one call per word. A 1000-word fill that starts part-way through a block goes from 1.96 to 1.56 ns per word (M4: 0.52 to 0.48). Fills that start on a block boundary keep their speed.
- Together, in commonstats, ns per draw: Normal 48.7 to 23.8, Gamma(2.5) 71.7 to 34.4, Beta(2, 5) 148.1 to 74.9, Bernoulli 12.4 to 4.9.
- Slower: opening a stream and reading 1 to 4 words takes 4–5% longer (about 1 ns), 8 to 32 words 12–18% longer; `seek` followed by one word 11% longer. Under Node, `next_u32` is 6–7% slower (`next_u64` 5–7% faster), and `fill_u32` with `simd128` 5% slower. In commonstats, a 10-dimensional multivariate normal vector with the inverse-CDF normal draw goes from 446 to 495 ns; with a ziggurat normal draw it goes from 227 to 118 ns.
- Apple M4 (clock not locked, best of 3): `next_u32` 1.36 to 0.62 ns per word, `next_u64` 2.51 to 1.27 ns, a 4096-word stream 5.06 to 2.60 µs; opening a stream and reading 1 to 4 words 22–28% slower (about 1.5 ns), 8 to 32 words 13–19% slower, `seek` followed by one word 9–11% slower.
- Changed: a `Philox` value is 304 bytes on x86_64 (was 48), 64 on default `wasm32` and 96 with `simd128`.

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
