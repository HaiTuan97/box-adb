#[path = "samples.rs"]
mod samples;

use std::hint::black_box;

use super::{ProtoError, UiNodeBin, decode_ui_bin, read_i32};
use samples::{clock_ns, compare};

#[inline(never)]
fn baseline_decode(buf: &[u8]) -> Result<Vec<UiNodeBin>, ProtoError> {
    if buf.len() < 2 {
        return Err(ProtoError::Truncated);
    }
    let count = u16::from_be_bytes([buf[0], buf[1]]) as usize;
    let mut pos = 2usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if pos + 17 > buf.len() {
            return Err(ProtoError::Truncated);
        }
        let clickable = buf[pos] != 0;
        let left = read_i32(&buf[pos + 1..pos + 5])?;
        let top = read_i32(&buf[pos + 5..pos + 9])?;
        let right = read_i32(&buf[pos + 9..pos + 13])?;
        let bottom = read_i32(&buf[pos + 13..pos + 17])?;
        pos += 17;

        let read_str = |p: &mut usize| -> Result<String, ProtoError> {
            if *p + 2 > buf.len() {
                return Err(ProtoError::Truncated);
            }
            let l = u16::from_be_bytes([buf[*p], buf[*p + 1]]) as usize;
            *p += 2;
            if *p + l > buf.len() {
                return Err(ProtoError::Truncated);
            }
            let s = std::str::from_utf8(&buf[*p..*p + l])
                .map_err(|_| ProtoError::InvalidUtf8)?
                .to_owned();
            *p += l;
            Ok(s)
        };

        let id = read_str(&mut pos)?;
        let text = read_str(&mut pos)?;
        let desc = read_str(&mut pos)?;
        out.push(UiNodeBin {
            id,
            text,
            desc,
            clickable,
            bounds: [left, top, right, bottom],
        });
    }
    Ok(out)
}

fn ui_fixture(count: usize, style: usize) -> Vec<u8> {
    let mut out = (count as u16).to_be_bytes().to_vec();
    for i in 0..count {
        out.push((i % 3) as u8);
        for bound in [-12, i as i32, 522, 723] {
            out.extend(bound.to_be_bytes());
        }
        let fields = match (style, i % 4) {
            (2, _) => ["", "", ""],
            (_, 0) => ["com.example:id/list_item_title", "Đo hiệu năng 👋", ""],
            (_, 1) => ["", "", "Quay lại"],
            (_, 2) => ["com.example:id/container", "", ""],
            (_, _) => ["", "Android settings", "Check for updates"],
        };
        for field in fields {
            out.extend((field.len() as u16).to_be_bytes());
            out.extend(field.as_bytes());
        }
    }
    out
}

#[test]
fn ui_decode_matches_wire_behavior() {
    let mut fixture = ui_fixture(4, 1);
    let expected = baseline_decode(&fixture).unwrap();
    assert_eq!(decode_ui_bin(&fixture).unwrap(), expected);
    for len in 0..fixture.len() {
        assert_eq!(decode_ui_bin(&fixture[..len]), Err(ProtoError::Truncated));
    }
    fixture.extend_from_slice(&[10, 20, 30]);
    assert_eq!(decode_ui_bin(&fixture).unwrap(), expected);

    // A read error in the first node has priority over missing later nodes.
    fixture[2 + 17 + 2] = 0xff;
    fixture[..2].copy_from_slice(&u16::MAX.to_be_bytes());
    assert_eq!(decode_ui_bin(&fixture), Err(ProtoError::InvalidUtf8));
    assert_eq!(decode_ui_bin(&[0xff, 0xff]), Err(ProtoError::Truncated));
}

#[test]
#[ignore = "release-mode microbenchmark"]
fn microbench_ui() {
    type Decode = fn(&[u8]) -> Result<Vec<UiNodeBin>, ProtoError>;
    println!("case,variant,p50_ns,p10_ns,p90_ns");
    for (size, style) in [(8, 1), (64, 1), (256, 1), (400, 1), (256, 2)] {
        let case = format!(
            "decode_ui_bin-{size}-{}",
            if style == 1 { "mixed" } else { "empty-strings" }
        );
        let input = ui_fixture(size, style);
        compare(&case, baseline_decode as Decode, decode_ui_bin, |run| {
            let iterations = (24_000 / size).max(64);
            let start = clock_ns();
            for _ in 0..iterations {
                drop(black_box(run(black_box(&input)).unwrap()));
            }
            (clock_ns() - start) as f64 / iterations as f64
        });
    }
}
