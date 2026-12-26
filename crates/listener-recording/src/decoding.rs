//! Decode an Ogg Opus packet into mono samples at the rate asked for; libopus
//! filters and mixes. Container boundaries, preskip and the final granule belong
//! to the caller.
use listener_library::SampleRate;
use std::{ffi::c_void, io, ptr::NonNull};

unsafe extern "C" {
    fn opus_decoder_create(rate: i32, channels: i32, error: &mut i32) -> *mut c_void;
    fn opus_decode(
        decoder: *mut c_void,
        packet: *const u8,
        length: i32,
        output: *mut i16,
        frames: i32,
        fec: i32,
    ) -> i32;
    fn opus_decoder_destroy(decoder: *mut c_void);
}

pub struct OpusDecoder {
    native: NonNull<c_void>,
}

impl OpusDecoder {
    pub fn new(rate: SampleRate) -> io::Result<Self> {
        let mut status = 0;
        // libopus owns this allocation until the matching destroy on Drop, and
        // refuses a rate it cannot give.
        let native = unsafe {
            opus_decoder_create(i32::try_from(rate.0).unwrap_or_default(), 1, &mut status)
        };
        Ok(Self {
            native: NonNull::new(native).ok_or(io::ErrorKind::InvalidData)?,
        })
    }

    pub fn decode(&mut self, packet: &[u8], samples: &mut [i16]) -> io::Result<usize> {
        let invalid = |_| io::Error::from(io::ErrorKind::InvalidData);
        let length = i32::try_from(packet.len()).map_err(invalid)?;
        let frames = i32::try_from(samples.len()).map_err(invalid)?;
        if length == 0 || frames == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // The decoder is exclusive. The frame capacity fits the writable slice,
        // and packet length names only readable bytes.
        let decoded = unsafe {
            opus_decode(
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
