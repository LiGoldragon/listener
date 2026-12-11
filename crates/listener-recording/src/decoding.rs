//! Decode an Ogg Opus packet into its canonical 48 kHz presentation samples.
//! Container boundaries, preskip and the final granule belong to the caller.
use listener_library::Channels;
use std::{ffi::c_void, io, ptr::NonNull};

unsafe extern "C" {
    fn opus_decoder_create(rate: i32, channels: i32, error: &mut i32) -> *mut c_void;
    fn opus_decode_float(
        decoder: *mut c_void,
        packet: *const u8,
        length: i32,
        output: *mut f32,
        frames: i32,
        fec: i32,
    ) -> i32;
    fn opus_decoder_destroy(decoder: *mut c_void);
}

pub struct OpusDecoder {
    native: NonNull<c_void>,
    width: usize,
}

impl OpusDecoder {
    pub fn new(channels: &Channels) -> io::Result<Self> {
        let width = match channels {
            Channels::Mono => 1,
            Channels::Stereo => 2,
        };
        let mut status = 0;
        // libopus owns this allocation until the matching destroy on Drop.
        let native = unsafe { opus_decoder_create(48000, width as i32, &mut status) };
        Ok(Self {
            native: NonNull::new(native).ok_or(io::ErrorKind::InvalidData)?,
            width,
        })
    }

    pub fn decode(&mut self, packet: &[u8], samples: &mut [f32]) -> io::Result<usize> {
        let invalid = |_| io::Error::from(io::ErrorKind::InvalidData);
        let length = i32::try_from(packet.len()).map_err(invalid)?;
        let frames = i32::try_from(samples.len() / self.width).map_err(invalid)?;
        if length == 0 || frames == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // The decoder is exclusive. The frame capacity times channel count fits
        // the writable slice, and packet length names only readable bytes.
        let decoded = unsafe {
            opus_decode_float(
                self.native.as_ptr(),
                packet.as_ptr(),
                length,
                samples.as_mut_ptr(),
                frames,
                0,
            )
        };
        usize::try_from(decoded).map_err(invalid)
    }
}
impl Drop for OpusDecoder {
    fn drop(&mut self) {
        unsafe {
            opus_decoder_destroy(self.native.as_ptr());
        }
    }
}
