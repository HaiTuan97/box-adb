//! Video/audio packet readers for the mirror sockets.

use std::fs::File;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use box_proto::{AudioPacket, VideoPacket};

use crate::decoder::create_platform_decoder;
use crate::gpu;


pub(crate) fn read_video_packet<R: Read>(stream: &mut R) -> io::Result<VideoPacket> {
    let mut hdr = [0u8; 21];
    stream.read_exact(&mut hdr)?;
    let (width, height, pts_us, is_config, is_keyframe, len) =
        VideoPacket::decode_header(&hdr)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    let mut payload = vec![0u8; len];
    if len > 0 {
        stream.read_exact(&mut payload)?;
    }
    Ok(VideoPacket {
        width,
        height,
        pts_us,
        is_config,
        is_keyframe,
        payload,
    })
}

pub(crate) fn read_audio_packet<R: Read>(stream: &mut R) -> io::Result<AudioPacket> {
    let mut hdr = [0u8; 21];
    stream.read_exact(&mut hdr)?;
    let (sample_rate, channels, pts_us, len) = AudioPacket::decode_header(&hdr)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    let mut payload = vec![0u8; len];
    if len > 0 {
        stream.read_exact(&mut payload)?;
    }
    Ok(AudioPacket {
        sample_rate,
        channels,
        pts_us,
        payload,
    })
}

/// Spawn the video reader/decoder thread publishing to the frame mailbox.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_video_reader(
    vid_port: u16,
    vid_sock: TcpStream,
    mailbox: Arc<gpu::LatestFrameMailbox>,
    shm_path: PathBuf,
    stop_flag: Arc<AtomicBool>,
    mut record_file: Option<File>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let Some(mut dec) = create_platform_decoder() else {
            return;
        };
        let mut last_shm_write = std::time::Instant::now()
            .checked_sub(Duration::from_secs(1))
            .unwrap_or_else(std::time::Instant::now);
        let mut cur_sock = Some(vid_sock);
        while !stop_flag.load(Ordering::Relaxed) {
            if cur_sock.is_none() {
                thread::sleep(Duration::from_millis(250));
                if let Ok(s) = TcpStream::connect(("127.0.0.1", vid_port)) {
                    let _ = s.set_nodelay(true);
                    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                    cur_sock = Some(s);
                }
                continue;
            }
            let sock = cur_sock.as_mut().unwrap();
            match read_video_packet(sock) {
                Ok(pkt) => {
                    if let Some(ref mut f) = record_file {
                        let _ = f.write_all(&pkt.payload);
                    }
                    if pkt.is_config {
                        let _ = dec.configure(&pkt.payload);
                    } else if let Ok(Some((w, h, buf))) = dec.decode(&pkt.payload) {
                        if last_shm_write.elapsed() >= Duration::from_millis(100) {
                            let _ = box_proto::shm::write_shm_frame(
                                &shm_path,
                                w as u32,
                                h as u32,
                                &buf,
                            );
                            last_shm_write = std::time::Instant::now();
                        }
                        mailbox.publish(gpu::FrameSurface::CpuArgb {
                            width: w,
                            height: h,
                            pixels: buf,
                        });
                    }
                }
                Err(ref e)
                    if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) =>
                {
                    continue;
                }
                Err(_) => {
                    cur_sock = None;
                }
            }
        }
    })
}
