//! Platform video decoders (VideoToolbox on macOS, OpenH264 elsewhere).

#[cfg(target_os = "macos")]
mod vt {
    use std::ffi::c_void;

    #[repr(C)]
    pub struct VtDecoder(c_void);

    #[allow(dead_code)]
    unsafe extern "C" {
        pub fn vt_decoder_new() -> *mut VtDecoder;
        pub fn vt_decoder_free(dec: *mut VtDecoder);
        pub fn vt_decoder_configure(dec: *mut VtDecoder, annexb: *const u8, len: usize) -> i32;
        pub fn vt_decoder_decode(dec: *mut VtDecoder, annexb: *const u8, len: usize) -> i32;
        pub fn vt_decoder_frame_ptr(dec: *const VtDecoder, w: *mut i32, h: *mut i32) -> *const u32;
        pub fn vt_annexb_avcc_size(annexb: *const u8, len: usize, out_avcc_len: *mut usize) -> i32;
        pub fn vt_annexb_to_avcc(
            annexb: *const u8,
            len: usize,
            out_buf: *mut *mut u8,
            out_len: *mut usize,
        ) -> i32;
        pub fn vt_avcc_free(buf: *mut u8);
    }

    pub struct VideoDecoder {
        raw: *mut VtDecoder,
    }

    unsafe impl Send for VideoDecoder {}

    impl VideoDecoder {
        pub fn new() -> Option<Self> {
            let raw = unsafe { vt_decoder_new() };
            if raw.is_null() { None } else { Some(Self { raw }) }
        }

        pub fn configure(&mut self, annexb: &[u8]) -> Result<(), i32> {
            let rc = unsafe { vt_decoder_configure(self.raw, annexb.as_ptr(), annexb.len()) };
            if rc == 0 { Ok(()) } else { Err(rc) }
        }

        pub fn decode(&mut self, annexb: &[u8]) -> Result<Option<(usize, usize, Vec<u32>)>, i32> {
            let rc = unsafe { vt_decoder_decode(self.raw, annexb.as_ptr(), annexb.len()) };
            if rc < 0 {
                return Err(rc);
            }
            if rc == 0 {
                let mut w = 0i32;
                let mut h = 0i32;
                let ptr = unsafe { vt_decoder_frame_ptr(self.raw, &mut w, &mut h) };
                if !ptr.is_null() && w > 0 && h > 0 {
                    let count = (w as usize) * (h as usize);
                    let slice = unsafe { std::slice::from_raw_parts(ptr, count) };
                    return Ok(Some((w as usize, h as usize, slice.to_vec())));
                }
            }
            Ok(None)
        }
    }

    impl Drop for VideoDecoder {
        fn drop(&mut self) {
            unsafe { vt_decoder_free(self.raw) };
        }
    }

    impl super::FrameDecoder for VideoDecoder {
        fn configure(&mut self, sps_pps: &[u8]) -> Result<(), String> {
            VideoDecoder::configure(self, sps_pps)
                .map_err(|code| format!("videotoolbox configure error {code}"))
        }

        fn decode(&mut self, annexb: &[u8]) -> Result<Option<(usize, usize, Vec<u32>)>, String> {
            VideoDecoder::decode(self, annexb)
                .map_err(|code| format!("videotoolbox decode error {code}"))
        }
    }
}


pub(crate) trait FrameDecoder: Send {
    fn configure(&mut self, sps_pps: &[u8]) -> Result<(), String>;
    fn decode(&mut self, annexb: &[u8]) -> Result<Option<(usize, usize, Vec<u32>)>, String>;
}

#[cfg(not(target_os = "macos"))]
mod sw {
    use openh264::decoder::Decoder;
    use openh264::formats::YUVSource;

    pub struct OpenH264Decoder {
        inner: Decoder,
        rgb_scratch: Vec<u8>,
    }

    impl OpenH264Decoder {
        pub fn new() -> Option<Self> {
            let inner = Decoder::new().ok()?;
            Some(Self {
                inner,
                rgb_scratch: Vec::new(),
            })
        }
    }

    impl super::FrameDecoder for OpenH264Decoder {
        fn configure(&mut self, sps_pps: &[u8]) -> Result<(), String> {
            let _ = self
                .inner
                .decode(sps_pps)
                .map_err(|e| format!("openh264 configure failed: {e}"))?;
            Ok(())
        }

        fn decode(&mut self, annexb: &[u8]) -> Result<Option<(usize, usize, Vec<u32>)>, String> {
            let Some(yuv) = self
                .inner
                .decode(annexb)
                .map_err(|e| format!("openh264 decode failed: {e}"))?
            else {
                return Ok(None);
            };
            let (w, h) = yuv.dimensions();
            let rgb_len = w * h * 3;
            if self.rgb_scratch.len() != rgb_len {
                self.rgb_scratch.resize(rgb_len, 0);
            }
            yuv.write_rgb8(&mut self.rgb_scratch);
            let pixels: Vec<u32> = self
                .rgb_scratch
                .as_chunks::<3>()
                .0
                .iter()
                .map(|px| ((px[0] as u32) << 16) | ((px[1] as u32) << 8) | (px[2] as u32))
                .collect();
            Ok(Some((w, h, pixels)))
        }
    }
}

pub(crate) fn create_platform_decoder() -> Option<Box<dyn FrameDecoder>> {
    #[cfg(target_os = "macos")]
    {
        vt::VideoDecoder::new().map(|d| Box::new(d) as Box<dyn FrameDecoder>)
    }
    #[cfg(not(target_os = "macos"))]
    {
        sw::OpenH264Decoder::new().map(|d| Box::new(d) as Box<dyn FrameDecoder>)
    }
}
