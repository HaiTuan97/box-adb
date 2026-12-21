//! Packet reader tests.

use super::*;
use std::io::{self};

use box_proto::{AudioPacket, VideoPacket};

use crate::stream::{read_audio_packet, read_video_packet};

#[test]
fn t13_05_read_video_and_audio_packets_short_reads_and_empty_payload() {
    let v1 = VideoPacket {
        width: 584,
        height: 1280,
        pts_us: 1001,
        is_config: true,
        is_keyframe: false,
        payload: vec![],
    };
    let v2 = VideoPacket {
        width: 584,
        height: 1280,
        pts_us: 2002,
        is_config: false,
        is_keyframe: true,
        payload: vec![0, 0, 0, 1, 0x65, 0x88, 0x84],
    };
    let mut v_stream = v1.encode().unwrap();
    v_stream.extend_from_slice(&v2.encode().unwrap());
    let mut vr = ChunkedReader {
        data: &v_stream,
        pos: 0,
        max_chunk: 5,
        reads_after_21: 0,
    };
    assert_eq!(read_video_packet(&mut vr).unwrap(), v1);
    assert_eq!(vr.pos, 21);
    assert_eq!(read_video_packet(&mut vr).unwrap(), v2);
    assert_eq!(vr.pos, v_stream.len());

    let a1 = AudioPacket {
        sample_rate: 48_000,
        channels: 2,
        pts_us: 3003,
        payload: vec![],
    };
    let a2 = AudioPacket {
        sample_rate: 48_000,
        channels: 2,
        pts_us: 4004,
        payload: vec![1, 2, 3, 4, 5, 6, 7, 8],
    };
    let mut a_stream = a1.encode().unwrap();
    a_stream.extend_from_slice(&a2.encode().unwrap());
    let mut ar = ChunkedReader {
        data: &a_stream,
        pos: 0,
        max_chunk: 7,
        reads_after_21: 0,
    };
    assert_eq!(read_audio_packet(&mut ar).unwrap(), a1);
    assert_eq!(ar.pos, 21);
    assert_eq!(read_audio_packet(&mut ar).unwrap(), a2);
    assert_eq!(ar.pos, a_stream.len());
}

#[test]
fn t13_06_rejects_bad_magic_oversized_and_truncated_before_payload_read() {
    // Max valid length accepted by header validator
    let mut max_hdr = [0u8; 21];
    max_hdr[0..4].copy_from_slice(&box_proto::VIDEO_MAGIC);
    max_hdr[17..21].copy_from_slice(&(box_proto::MAX_FRAME_SIZE as u32).to_be_bytes());
    assert_eq!(
        VideoPacket::decode_header(&max_hdr).unwrap().5,
        box_proto::MAX_FRAME_SIZE
    );

    // Oversized rejected before payload read
    let mut over = max_hdr;
    over[17..21].copy_from_slice(&((box_proto::MAX_FRAME_SIZE as u32) + 1).to_be_bytes());
    let mut buf = over.to_vec();
    buf.extend_from_slice(&[0xAA; 64]);
    let mut r = ChunkedReader {
        data: &buf,
        pos: 0,
        max_chunk: 21,
        reads_after_21: 0,
    };
    assert_eq!(
        read_video_packet(&mut r).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
    assert_eq!(r.reads_after_21, 0);

    // Bad magic rejected before payload read
    let mut bad_magic = buf.clone();
    bad_magic[0..4].copy_from_slice(b"NOPE");
    let mut r2 = ChunkedReader {
        data: &bad_magic,
        pos: 0,
        max_chunk: 21,
        reads_after_21: 0,
    };
    assert_eq!(
        read_audio_packet(&mut r2).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
    assert_eq!(r2.reads_after_21, 0);

    // Short header -> UnexpectedEof
    let mut r3 = ChunkedReader {
        data: &max_hdr[..10],
        pos: 0,
        max_chunk: 10,
        reads_after_21: 0,
    };
    assert_eq!(
        read_video_packet(&mut r3).unwrap_err().kind(),
        io::ErrorKind::UnexpectedEof
    );

    // Short payload -> UnexpectedEof
    let mut short_payload = AudioPacket {
        sample_rate: 48_000,
        channels: 2,
        pts_us: 1,
        payload: vec![1, 2, 3, 4, 5, 6],
    }
    .encode()
    .unwrap();
    short_payload.truncate(23);
    let mut r4 = ChunkedReader {
        data: &short_payload,
        pos: 0,
        max_chunk: 32,
        reads_after_21: 0,
    };
    assert_eq!(
        read_audio_packet(&mut r4).unwrap_err().kind(),
        io::ErrorKind::UnexpectedEof
    );
}

#[test]
#[ignore]
fn t13_07_direct_packet_read_benchmark() {
    use std::io::Cursor;
    use std::time::Instant;

    let bench_case = |label: &str, encoded: &[u8], payload_len: usize, is_audio: bool| {
        // Warmup
        for _ in 0..3 {
            let mut cur = Cursor::new(encoded);
            if is_audio {
                let _ = read_audio_packet(&mut cur).unwrap();
            } else {
                let _ = read_video_packet(&mut cur).unwrap();
            }
        }
        let mut samples_ns = Vec::with_capacity(15);
        for _ in 0..15 {
            let t0 = Instant::now();
            let mut cur = Cursor::new(encoded);
            if is_audio {
                let _ = read_audio_packet(&mut cur).unwrap();
            } else {
                let _ = read_video_packet(&mut cur).unwrap();
            }
            samples_ns.push(t0.elapsed().as_nanos() as f64);
        }
        samples_ns.sort_by(|a, b| a.total_cmp(b));
        let p50 = samples_ns[7];
        let p90 = samples_ns[13];
        let mib_s = (payload_len as f64 / (1024.0 * 1024.0)) / (p50 / 1e9);
        println!("{label}: p50={p50:.0} ns/pkt, p90={p90:.0} ns/pkt, throughput={mib_s:.1} MiB/s");
    };

    let pcm = AudioPacket {
        sample_rate: 48_000,
        channels: 2,
        pts_us: 1,
        payload: vec![0x55; 2048],
    }
    .encode()
    .unwrap();
    bench_case("P5AU 2KiB", &pcm, 2048, true);

    let v32 = VideoPacket {
        width: 584,
        height: 1280,
        pts_us: 2,
        is_config: false,
        is_keyframe: false,
        payload: vec![0x77; 32 * 1024],
    }
    .encode()
    .unwrap();
    bench_case("P5VD 32KiB", &v32, 32 * 1024, false);

    let v256 = VideoPacket {
        width: 584,
        height: 1280,
        pts_us: 3,
        is_config: false,
        is_keyframe: true,
        payload: vec![0x99; 256 * 1024],
    }
    .encode()
    .unwrap();
    bench_case("P5VD 256KiB", &v256, 256 * 1024, false);
}
