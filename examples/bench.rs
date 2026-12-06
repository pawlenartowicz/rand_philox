//! Throughput of the stream API: `cargo run --release --example bench`.
//!
//! Prints nanoseconds per output for each access pattern, the minimum over
//! several timed repetitions (the first repetition is a discarded warm-up).

use rand_philox::Philox;
use std::hint::black_box;
use std::time::Instant;

const WORDS: usize = 1 << 24;
const SEEKS: usize = 1 << 20;
const REPS: usize = 7;

/// Minimum seconds over `REPS` timed runs of `f`, after one warm-up run.
fn time(mut f: impl FnMut()) -> f64 {
    f();
    (0..REPS)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_secs_f64()
        })
        .fold(f64::INFINITY, f64::min)
}

fn report(name: &str, secs: f64, n: usize) {
    println!("{name:<24} {:7.3} ns", secs * 1e9 / n as f64);
}

fn main() {
    let mut r = Philox::from_u64_seed(1);

    let s = time(|| {
        let mut acc = 0u32;
        for _ in 0..WORDS {
            acc ^= r.next_u32();
        }
        black_box(acc);
    });
    report("next_u32 / word", s, WORDS);

    let s = time(|| {
        let mut acc = 0u64;
        for _ in 0..WORDS / 2 {
            acc ^= r.next_u64();
        }
        black_box(acc);
    });
    report("next_u64 / u64", s, WORDS / 2);

    let mut buf = vec![0u32; 1024];
    let s = time(|| {
        for _ in 0..WORDS / buf.len() {
            r.fill_u32(&mut buf);
            black_box(&buf);
        }
    });
    report("fill_u32(1024) / word", s, WORDS);

    // `black_box` between seek and read: otherwise the optimizer sees that only
    // one word of the refill is used and skips computing the rest.
    let s = time(|| {
        let mut acc = 0u32;
        for i in 0..SEEKS as u128 {
            black_box(&mut r).seek(i * 7919);
            acc ^= black_box(&mut r).next_u32();
        }
        black_box(acc);
    });
    report("seek + next_u32 / op", s, SEEKS);
}
