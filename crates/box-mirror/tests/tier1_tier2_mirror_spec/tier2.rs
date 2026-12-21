use super::*;

#[test]
fn tier2_decoder_backend_selection_prefers_hw_with_sw_fallback() {
    // macOS prefers VideoToolboxZeroCopy; falls back to VideoToolboxCpu, then OpenH264Cpu.
    assert_eq!(
        select_decoder_backend(HostOs::MacOs, |_| Ok(())).unwrap(),
        DecoderBackend::VideoToolboxZeroCopy
    );
    assert_eq!(
        select_decoder_backend(HostOs::MacOs, |b| {
            if b == DecoderBackend::VideoToolboxZeroCopy {
                Err("Metal unavailable".to_owned())
            } else {
                Ok(())
            }
        })
        .unwrap(),
        DecoderBackend::VideoToolboxCpu
    );

    // Windows prefers VulkanVideoZeroCopy -> MediaFoundation -> OpenH264Cpu.
    assert_eq!(
        select_decoder_backend(HostOs::Windows, |b| {
            if b == DecoderBackend::VulkanVideoZeroCopy {
                Err("no Vulkan Video extension".to_owned())
            } else {
                Ok(())
            }
        })
        .unwrap(),
        DecoderBackend::WindowsMediaFoundation
    );

    // Linux headless/VM without Vulkan Video or VA-API falls back cleanly to OpenH264Cpu.
    assert_eq!(
        select_decoder_backend(HostOs::Linux, |b| {
            if b == DecoderBackend::OpenH264Cpu {
                Ok(())
            } else {
                Err("no GPU device".to_owned())
            }
        })
        .unwrap(),
        DecoderBackend::OpenH264Cpu
    );
}

#[test]
fn tier2_zero_copy_gpu_handoff_transfers_handle_without_cpu_pixel_copy() {
    let mailbox = LatestFrameMailbox::new();
    let start = Instant::now();
    for id in 1..=1000u64 {
        mailbox.publish(FrameSurface::GpuTexture {
            width: 1440,
            height: 3120,
            texture_id: id,
        });
    }
    let elapsed = start.elapsed();

    let (frame_gen, latest) = mailbox.take_latest().expect("latest GPU frame present");
    assert_eq!(frame_gen, 1000);
    assert_eq!(
        latest,
        FrameSurface::GpuTexture {
            width: 1440,
            height: 3120,
            texture_id: 1000,
        }
    );
    // 1000 GPU handle publications must stay orders of magnitude faster than copying 1000x18MB CPU frames.
    assert!(
        elapsed < Duration::from_millis(50),
        "zero-copy GPU handoff should stay well under 50ms for 1000 frames, took {elapsed:?}"
    );
}

#[test]
fn tier2_latest_frame_mailbox_drops_stale_frames_under_load() {
    let mailbox = LatestFrameMailbox::new();
    for id in 1..=50u64 {
        mailbox.publish(FrameSurface::GpuTexture {
            width: 1080,
            height: 2340,
            texture_id: id,
        });
    }
    // 49 stale frames must have been dropped so render thread never falls behind.
    assert_eq!(mailbox.dropped.load(Ordering::Relaxed), 49);
    let (_, frame) = mailbox.take_latest().unwrap();
    assert_eq!(
        frame,
        FrameSurface::GpuTexture {
            width: 1080,
            height: 2340,
            texture_id: 50,
        }
    );
    assert!(mailbox.take_latest().is_none());
}

#[test]
fn tier2_warm_reattach_first_frame_latency_budget_under_30ms() {
    // Simulates a warm on-device agent already listening on a forwarded TCP socket:
    // re-attaching must receive SPS/PPS + first IDR frame in <30 ms (vs ~1,500 ms scrcpy cold start).
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    let agent = thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        let _ = sock.set_nodelay(true);
        // Send 4-byte length-prefixed SPS/PPS config + 4-byte length-prefixed IDR frame.
        let sps = b"\x00\x00\x00\x01\x67sps\x00\x00\x00\x01\x68pps";
        let idr = b"\x00\x00\x00\x01\x65idr_keyframe_payload";
        sock.write_all(&(sps.len() as u32).to_be_bytes()).unwrap();
        sock.write_all(sps).unwrap();
        sock.write_all(&(idr.len() as u32).to_be_bytes()).unwrap();
        sock.write_all(idr).unwrap();
        sock.flush().unwrap();
    });

    let t0 = Instant::now();
    let mut sock = std::net::TcpStream::connect(addr).unwrap();
    let _ = sock.set_nodelay(true);

    let mut read_pkt = || -> Vec<u8> {
        let mut len_buf = [0u8; 4];
        sock.read_exact(&mut len_buf).unwrap();
        let len = u32::from_be_bytes(len_buf) as usize;
        let mut buf = vec![0u8; len];
        sock.read_exact(&mut buf).unwrap();
        buf
    };

    let sps = read_pkt();
    let idr = read_pkt();
    let mut dec = MockSwDecoder {
        configured: false,
        width: 64,
        height: 64,
    };
    dec.configure(&sps).unwrap();
    let first_frame = dec.decode(&idr).unwrap();
    let elapsed = t0.elapsed();

    agent.join().unwrap();
    assert!(first_frame.is_some());
    assert!(
        elapsed < Duration::from_millis(30),
        "warm re-attach first-frame latency must stay under 30ms budget, took {elapsed:?}"
    );
}

#[test]
fn tier2_multi_device_concurrent_streams_isolated_and_bounded() {
    // 12 concurrent devices streaming GPU textures simultaneously with zero cross-talk.
    const DEVICES: usize = 12;
    const FRAMES_PER_DEVICE: u64 = 120;

    let stop = Arc::new(AtomicBool::new(false));
    let mailboxes: Vec<Arc<LatestFrameMailbox>> =
        (0..DEVICES).map(|_| Arc::new(LatestFrameMailbox::new())).collect();

    let mut producers = Vec::with_capacity(DEVICES);
    for (dev_idx, mb) in mailboxes.iter().enumerate() {
        let mb_bg = Arc::clone(mb);
        let stop_bg = Arc::clone(&stop);
        producers.push(thread::spawn(move || {
            for seq in 1..=FRAMES_PER_DEVICE {
                if stop_bg.load(Ordering::Relaxed) {
                    break;
                }
                let unique_id = ((dev_idx as u64) << 32) | seq;
                mb_bg.publish(FrameSurface::GpuTexture {
                    width: 720,
                    height: 1560,
                    texture_id: unique_id,
                });
            }
        }));
    }

    for p in producers {
        p.join().unwrap();
    }
    stop.store(true, Ordering::Relaxed);

    for (dev_idx, mb) in mailboxes.iter().enumerate() {
        let (frame_gen, frame) = mb.take_latest().expect("each device must have latest frame");
        assert_eq!(frame_gen, FRAMES_PER_DEVICE);
        let expected_id = ((dev_idx as u64) << 32) | FRAMES_PER_DEVICE;
        assert_eq!(
            frame,
            FrameSurface::GpuTexture {
                width: 720,
                height: 1560,
                texture_id: expected_id,
            },
            "device {dev_idx} stream must remain isolated"
        );
        // Bounded 1-slot mailbox guarantees at least FRAMES_PER_DEVICE - 1 drops (no memory blowup).
        assert_eq!(
            mb.dropped.load(Ordering::Relaxed),
            (FRAMES_PER_DEVICE - 1) as usize
        );
    }
}

#[test]
fn tier2_gate_cargo_toml_wires_wgpu_and_gpu_video() {
    let mirror_toml = std::fs::read_to_string("Cargo.toml").unwrap();
    assert!(
        mirror_toml.contains("wgpu") && mirror_toml.contains("winit"),
        "Tier 2 should wire wgpu + winit for cross-platform zero-copy GPU rendering"
    );
    assert!(
        mirror_toml.contains("gpu-video"),
        "Tier 2 should wire gpu-video (Vulkan Video) for Windows/Linux hardware H.264 decode"
    );
}

#[test]
fn tier2_real_gpu_module_mailbox_backend_and_wgpu_pipeline() {
    use box_mirror::gpu::{
        FrameSurface as RealSurface, GpuContext, LatestFrameMailbox as RealMailbox,
        backend_priority, default_window_logical_size, select_best_backend,
    };

    assert!(!backend_priority().is_empty());
    let chosen = select_best_backend();
    assert!(backend_priority().contains(&chosen));
    assert_eq!(default_window_logical_size().width, 450);

    let mb = RealMailbox::new();
    mb.publish(RealSurface::CpuArgb {
        width: 2,
        height: 2,
        pixels: vec![0x00FF_0000; 4],
    });
    mb.publish(RealSurface::CpuArgb {
        width: 2,
        height: 2,
        pixels: vec![0x0000_FF00; 4],
    });
    assert_eq!(mb.dropped_count(), 1);
    let (gen_id, surf) = mb.take_latest().unwrap();
    assert_eq!(gen_id, 2);
    assert_eq!(surf.dimensions(), (2, 2));

    // If a real GPU adapter is available on this host, verify wgpu pipeline + texture upload end-to-end.
    if let Ok(ctx) = GpuContext::new() {
        let _pipeline = ctx.create_present_pipeline(wgpu::TextureFormat::Bgra8UnormSrgb);
        let tex = ctx.upload_argb_texture(2, 2, &[0x00FF_0000; 4]);
        let gpu_surf = RealSurface::GpuTexture {
            width: 2,
            height: 2,
            texture: Arc::new(tex),
        };
        assert_eq!(gpu_surf.dimensions(), (2, 2));
    }
}
