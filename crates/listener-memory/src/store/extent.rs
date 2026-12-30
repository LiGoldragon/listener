//! Read the pinned redb 4.1 super-header extent, before the allocator
//! asserts that the underlying file is at least that long. This is not a
//! database open: it neither repairs nor writes the store.
use crate::Error;
use std::{fs::File, io::Read, path::Path};

const MAGIC: &[u8] = b"redb\x1a\x0a\xa9\x0d\x0a";
const SUPER_HEADER_BYTES: u64 = 64 + 2 * 128;
const EXTENT_OFFSET: usize = 12;

pub(super) fn check(path: &Path) -> Result<(), Error> {
    let mut file = File::open(path)?;
    let bytes = file.metadata()?.len();
    let mut header = Vec::new();
    (&mut file)
        .take(SUPER_HEADER_BYTES)
        .read_to_end(&mut header)?;
    if !header.starts_with(MAGIC) && !MAGIC.starts_with(&header) {
        return Ok(()); // The existing typed open handles non-redb files.
    }
    let truncated = |required| Error::TruncatedStore {
        path: path.to_path_buf(),
        bytes,
        required,
    };
    if header.len() < SUPER_HEADER_BYTES as usize {
        return Err(truncated(SUPER_HEADER_BYTES));
    }
    let mut fields = header[EXTENT_OFFSET..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&field| u64::from(u32::from_le_bytes(field)));
    let page = fields.next().unwrap_or_default();
    let region_header = fields.next().unwrap_or_default();
    let region_data = fields.next().unwrap_or_default();
    let full_regions = fields.next().unwrap_or_default();
    let last_data = fields.next().unwrap_or_default();
    if page < SUPER_HEADER_BYTES
        || !page.is_power_of_two()
        || region_data == 0
        || last_data > region_data
        || full_regions + last_data == 0
    {
        return Err(Error::UnrecognizedStore);
    }
    // One super-header page, all whole regions, then the partial region
    // (which has its own region header only if it exists).
    let last_region = if last_data == 0 {
        0
    } else {
        region_header + last_data
    };
    let required = (region_header + region_data)
        .checked_mul(full_regions)
        .and_then(|pages| pages.checked_add(1 + last_region))
        .and_then(|pages| pages.checked_mul(page))
        .ok_or(Error::UnrecognizedStore)?;
    if bytes < required {
        return Err(truncated(required));
    }
    Ok(())
}
