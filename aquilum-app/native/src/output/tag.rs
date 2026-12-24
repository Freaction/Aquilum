use std::sync::atomic::{AtomicU64, Ordering};

const PIXELS: usize = 8;
const COLOR: u32 = 0x00ff_ffff;

static SHOWN: AtomicU64 = AtomicU64::new(1 << 32);

pub(super) fn age(buffer: &[u32]) -> usize {
    let tag = buffer.iter().take(PIXELS).rev().fold(0, |tag, pixel| tag << 8 | u64::from(pixel >> 24));
    usize::try_from((SHOWN.load(Ordering::Relaxed) + 1).saturating_sub(tag)).unwrap_or(0)
}

pub(super) fn put(buffer: &mut [u32]) {
    let tag = SHOWN.fetch_add(1, Ordering::Relaxed) + 1;
    for (pixel, byte) in buffer.iter_mut().take(PIXELS).zip(tag.to_le_bytes()) {
        *pixel = *pixel & COLOR | u32::from(byte) << 24;
    }
}
