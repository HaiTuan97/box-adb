#[cfg(target_os = "macos")]
pub fn clock_ns() -> u64 {
    const CLOCK_THREAD_CPUTIME_ID: i32 = 16;

    unsafe extern "C" {
        fn clock_gettime_nsec_np(clock_id: i32) -> u64;
    }

    // Darwin's thread CPU clock excludes time spent waiting for a core.
    unsafe { clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) }
}

#[cfg(not(target_os = "macos"))]
pub fn clock_ns() -> u64 {
    use std::sync::OnceLock;
    use std::time::Instant;

    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

pub fn compare<F: Copy>(case: &str, before: F, after: F, mut sample: impl FnMut(F) -> f64) {
    const WARMUP: usize = 2;
    const SAMPLES: usize = 15;
    let mut times = [[0.0; SAMPLES]; 2];
    let implementations = [before, after];

    for round in 0..WARMUP + SAMPLES {
        for offset in 0..2 {
            let i = (round + offset) % 2;
            let ns_per_op = sample(implementations[i]);
            if round >= WARMUP {
                times[i][round - WARMUP] = ns_per_op;
            }
        }
    }

    for (name, times) in ["baseline", "current"].iter().zip(&mut times) {
        times.sort_by(f64::total_cmp);
        println!(
            "{case},{name},{:.3},{:.3},{:.3}",
            times[7], times[1], times[13]
        );
    }
}
