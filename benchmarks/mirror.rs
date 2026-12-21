#[path = "samples.rs"]
mod samples;

use std::hint::black_box;

use super::AudioRingBuffer;
#[cfg(target_os = "macos")]
use super::BAR_HEIGHT;
use samples::{clock_ns, compare};

#[inline(never)]
fn baseline_push(ring: &mut AudioRingBuffer, samples: &[i16]) {
    for &sample in samples {
        if ring.buf.len() >= ring.max_samples {
            ring.buf.pop_front();
        }
        ring.buf.push_back(sample);
    }
}

#[inline(never)]
fn current_push(ring: &mut AudioRingBuffer, samples: &[i16]) {
    ring.push_pcm(samples);
}

#[inline(never)]
fn baseline_pop(ring: &mut AudioRingBuffer, out: &mut [i16]) {
    for slot in out {
        *slot = ring.buf.pop_front().unwrap_or(0);
    }
}

#[inline(never)]
fn current_pop(ring: &mut AudioRingBuffer, out: &mut [i16]) {
    ring.pop_into(out);
}

fn rings(queued: usize) -> Vec<AudioRingBuffer> {
    const CAPACITY: usize = 19_200;

    (0..32)
        .map(|i| {
            let mut ring = AudioRingBuffer::new(CAPACITY);
            if i % 2 == 0 {
                // Set the deque head two slots from the end before filling it.
                ring.buf.resize(CAPACITY - 2, -1);
                ring.buf.drain(..CAPACITY - 3);
                ring.buf.pop_front();
            }
            ring.buf.extend((0..queued).map(|sample| sample as i16));
            ring
        })
        .collect()
}

#[cfg(target_os = "macos")]
#[inline(never)]
fn baseline_bar(buf: &mut [u32], width: usize, video_h: usize, screen_is_off: bool) {
    let colors = [
        0x0026_2B33u32,
        0x002E_3440u32,
        if screen_is_off {
            0x003B_82F6
        } else {
            0x0026_2B33
        },
        0x002E_3440u32,
    ];
    for y in video_h..video_h + BAR_HEIGHT {
        for x in 0..width {
            let zone = ((x * 4) / width.max(1)).min(3);
            let is_border = y == video_h || (x > 0 && (x * 4) % width.max(1) < 4);
            buf[y * width + x] = if is_border { 0x004C_566A } else { colors[zone] };
        }
    }
}

#[cfg(target_os = "macos")]
#[inline(never)]
fn current_bar(buf: &mut [u32], width: usize, video_h: usize, screen_is_off: bool) {
    super::draw_quick_bar(buf, width, video_h, screen_is_off);
}

#[test]
#[ignore = "release-mode microbenchmark"]
fn microbench_mirror() {
    const BATCHES: usize = 64;

    println!("case,variant,p50_ns,p10_ns,p90_ns");
    type Push = fn(&mut AudioRingBuffer, &[i16]);
    for (case, queued, n) in [
        ("1024-room", 4096, 1024),
        ("1024-full", 19_200, 1024),
        ("128-room", 512, 128),
        ("1024-partial-overflow", 19_200 - 256, 1024),
    ] {
        let input: Vec<i16> = (0..n as i16).collect();
        compare(
            &format!("push_pcm-{case}"),
            baseline_push as Push,
            current_push,
            |run| {
                let mut rings = rings(queued);
                let excess = (queued + n).min(19_200) - queued;
                let mut elapsed = 0;
                for _ in 0..BATCHES {
                    let start = clock_ns();
                    for ring in &mut rings {
                        run(black_box(ring), black_box(&input));
                    }
                    elapsed += clock_ns() - start;
                    for ring in &mut rings {
                        ring.buf.drain(..excess);
                    }
                }
                elapsed as f64 / (BATCHES * rings.len()) as f64
            },
        );
    }

    type Pop = fn(&mut AudioRingBuffer, &mut [i16]);
    for (case, queued, n) in [
        ("512-ready", 4096, 512),
        ("1024-ready", 4096, 1024),
        ("1024-half", 512, 1024),
        ("1024-empty", 0, 1024),
    ] {
        let input: Vec<i16> = (0..n as i16).collect();
        compare(
            &format!("pop_into-{case}"),
            baseline_pop as Pop,
            current_pop,
            |run| {
                let mut rings = rings(queued);
                let mut out = vec![0; n * rings.len()];
                let mut elapsed = 0;
                for _ in 0..BATCHES {
                    let start = clock_ns();
                    for (ring, out) in rings.iter_mut().zip(out.chunks_exact_mut(n)) {
                        run(black_box(ring), black_box(out));
                    }
                    black_box(&out);
                    elapsed += clock_ns() - start;
                    for ring in &mut rings {
                        ring.buf.extend(input[..queued.min(n)].iter().copied());
                    }
                }
                elapsed as f64 / (BATCHES * rings.len()) as f64
            },
        );
    }

    #[cfg(target_os = "macos")]
    for width in [501, 582, 822, 1080, 1768] {
        const VIDEO_HEIGHT: usize = 3;
        type Draw = fn(&mut [u32], usize, usize, bool);
        let mut buf = vec![0; width * (VIDEO_HEIGHT + BAR_HEIGHT)];
        compare(
            &format!("draw_quick_bar-{width}"),
            baseline_bar as Draw,
            current_bar,
            |run| {
                let start = clock_ns();
                for i in 0..BATCHES {
                    run(
                        black_box(&mut buf),
                        black_box(width),
                        black_box(VIDEO_HEIGHT),
                        black_box(i % 2 != 0),
                    );
                    black_box(&buf);
                }
                (clock_ns() - start) as f64 / BATCHES as f64
            },
        );
    }
}

#[cfg(target_os = "macos")]
#[test]
fn bar_matches_original_pixels() {
    for width in (0..257).chain([501, 582, 822, 1080, 1768]) {
        for video_h in [0, 3] {
            for off in [false, true] {
                let mut expected = vec![42; width * (video_h + BAR_HEIGHT) + 9];
                let mut observed = expected.clone();
                baseline_bar(&mut expected, width, video_h, off);
                super::draw_quick_bar(&mut observed, width, video_h, off);
                assert_eq!(
                    expected, observed,
                    "width {width}, height {video_h}, off {off}"
                );
            }
        }
    }
}
