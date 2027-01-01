use super::{Error, Format, Options};
use alloc::{boxed::Box, vec::Vec};
use core::ptr;

#[repr(C)]
pub struct Buffer {
    data: *mut u8,
    size: usize,
    consumed: usize,
}

/// # Safety
/// input must describe a readable slice and result must be writable and disjoint.
#[no_mangle]
pub unsafe extern "C" fn rcc_decode_v1(
    format: u32,
    input: *const u8,
    len: usize,
    limit: usize,
    expected: usize,
    flags: u32,
    result: *mut Buffer,
) -> u32 {
    unsafe {
        decode_buffer(
            format,
            input,
            len,
            limit,
            expected,
            flags,
            result,
            ptr::null_mut(),
        )
    }
}

/// # Safety
/// Same buffers as rcc_decode_v1. State must point to independent writable storage.
#[no_mangle]
pub unsafe extern "C" fn rcc_decode_gam_v1(
    input: *const u8,
    len: usize,
    limit: usize,
    result: *mut Buffer,
    state: *mut super::GamState,
) -> u32 {
    if state.is_null() {
        return Error::Argument as u32;
    }
    unsafe {
        decode_buffer(
            Format::Gam as u32,
            input,
            len,
            limit,
            usize::MAX,
            0,
            result,
            state,
        )
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn decode_buffer(
    format: u32,
    input: *const u8,
    len: usize,
    limit: usize,
    expected: usize,
    flags: u32,
    result: *mut Buffer,
    gam: *mut super::GamState,
) -> u32 {
    let format = match format {
        1 => Format::Yaz0,
        2 => Format::Mio0,
        3 => Format::Yay0,
        4 => Format::Lz10,
        5 => Format::Lz11,
        6 => Format::Vpk0,
        7 => Format::Kosinski,
        8 => Format::Saxman,
        9 => Format::TokenLzss,
        10 => Format::Gam,
        11 => Format::Enigma,
        12 => Format::Nemesis,
        13 => Format::FlaggedLz,
        _ => return Error::Argument as u32,
    };
    let byte_flags = flags & 8 != 0;
    if input.is_null()
        || result.is_null()
        || len > isize::MAX as usize
        || flags & !31 != 0
        || (flags & 16 != 0 && format != Format::Saxman)
        || (byte_flags && format != Format::Mio0)
    {
        return Error::Argument as u32;
    }
    let opts = Options {
        limit,
        expected: (expected != usize::MAX).then_some(expected),
        allow_empty: flags & 2 != 0,
        clip_last_match: flags & 4 != 0,
    };
    let data = unsafe { core::slice::from_raw_parts(input, len) };
    let mut bytes = Vec::new();
    let validate = flags & 1 != 0;
    match super::walk(
        format,
        data,
        opts,
        byte_flags || flags & 16 != 0,
        if validate { None } else { Some(&mut bytes) },
    ) {
        Err(e) => e as u32,
        Ok(info) => {
            let data = if validate || bytes.is_empty() {
                ptr::null_mut()
            } else {
                Box::into_raw(bytes.into_boxed_slice()) as *mut u8
            };
            unsafe {
                if let Some(state) = info.gam {
                    if !gam.is_null() {
                        gam.write(state);
                    }
                }
                result.write(Buffer {
                    data,
                    size: info.declared,
                    consumed: info.consumed,
                })
            };
            0
        }
    }
}
/// # Safety
/// Pass an unmodified successful result once, or an all-zero buffer.
#[no_mangle]
pub unsafe extern "C" fn rcc_release_v1(result: *mut Buffer) {
    if let Some(buf) = unsafe { result.as_mut() } {
        if !buf.data.is_null() {
            unsafe {
                drop(Box::from_raw(ptr::slice_from_raw_parts_mut(
                    buf.data, buf.size,
                )))
            };
        }
        *buf = Buffer {
            data: ptr::null_mut(),
            size: 0,
            consumed: 0,
        };
    }
}
