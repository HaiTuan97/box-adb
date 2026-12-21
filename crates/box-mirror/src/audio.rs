//! Audio ring buffer for playback.

use std::collections::VecDeque;
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::stream::read_audio_packet;


pub struct AudioRingBuffer {
    pub(crate) buf: VecDeque<i16>,
    pub(crate) max_samples: usize,
}

impl AudioRingBuffer {
    pub fn new(max_samples: usize) -> Self {
        Self {
            buf: VecDeque::with_capacity(max_samples),
            max_samples,
        }
    }

    pub fn push_pcm(&mut self, samples: &[i16]) {
        // Keep only the input suffix that can survive the capacity limit.
        let samples = &samples[samples.len().saturating_sub(self.max_samples)..];
        let excess = (self.buf.len() + samples.len()).saturating_sub(self.max_samples);
        self.buf.drain(..excess);
        self.buf.extend(samples.iter().copied());
    }

    pub fn pop_into(&mut self, out: &mut [i16]) {
        let copied = out.len().min(self.buf.len());
        let (data, silence) = out.split_at_mut(copied);
        let (first, second) = self.buf.as_slices();
        let (front, wrapped) = data.split_at_mut(first.len().min(copied));
        front.copy_from_slice(&first[..front.len()]);
        wrapped.copy_from_slice(&second[..wrapped.len()]);
        silence.fill(0);
        self.buf.drain(..copied);
    }
}

/// Spawn the audio playback thread for a connected audio port.
pub(crate) fn spawn_audio_thread(aport: u16) {
    std::thread::spawn(move || {
            use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
            let mut aud_sock = None;
            for _ in 0..25 {
                if let Ok(s) = TcpStream::connect(("127.0.0.1", aport)) {
                    let _ = s.set_nodelay(true);
                    aud_sock = Some(s);
                    break;
                }
                thread::sleep(Duration::from_millis(120));
            }
            let Some(mut aud_sock) = aud_sock else { return };
            let ring = Arc::new(Mutex::new(AudioRingBuffer::new(48_000 * 2 / 5))); // ~200ms max
            let ring_cb = Arc::clone(&ring);

            let host = cpal::default_host();
            let _stream = host.default_output_device().and_then(|dev| {
                let cfg = cpal::StreamConfig {
                    channels: 2,
                    sample_rate: cpal::SampleRate(48_000),
                    buffer_size: cpal::BufferSize::Default,
                };
                dev.build_output_stream(
                    &cfg,
                    move |data: &mut [f32], _| {
                        let mut scratch = [0i16; 4096];
                        let n = data.len().min(scratch.len());
                        if let Ok(mut g) = ring_cb.try_lock() {
                            g.pop_into(&mut scratch[..n]);
                        }
                        for (dst, src) in data[..n].iter_mut().zip(scratch[..n].iter()) {
                            *dst = f32::from(*src) / 32768.0;
                        }
                        for dst in &mut data[n..] {
                            *dst = 0.0;
                        }
                    },
                    |_| {},
                    None,
                )
                .ok()
            });
            if let Some(ref st) = _stream {
                let _ = st.play();
            }
            while let Ok(pkt) = read_audio_packet(&mut aud_sock) {
                let samples: Vec<i16> = pkt
                    .payload
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| i16::from_le_bytes(*c))
                    .collect();
                if let Ok(mut g) = ring.lock() {
                    g.push_pcm(&samples);
                }
            }
    });
}
