//! Whole-buffer decoders. Offsets in the result are relative to the input slice.
#![cfg_attr(all(target_os = "none", target_arch = "aarch64"), no_std)]

extern crate alloc;
use alloc::vec::Vec;

#[cfg(all(target_os = "none", target_arch = "aarch64"))]
mod switch;
mod ffi;
mod streams;
mod vpk;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Format {
    Yaz0 = 1,
    Mio0 = 2,
    Yay0 = 3,
    Lz10 = 4,
    Lz11 = 5,
    Vpk0 = 6,
    Kosinski = 7,
    Saxman = 8,
    TokenLzss = 9,
    Gam = 10,
    Enigma = 11,
    Nemesis = 12,
    FlaggedLz = 13,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Error {
    Header = 1,
    Truncated,
    Size,
    Distance,
    Overrun,
    Tree,
    Allocation,
    Argument,
}
type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub limit: usize,
    pub expected: Option<usize>,
    pub allow_empty: bool,
    /// Some legacy map readers stop inside the final match.
    pub clip_last_match: bool,
}
impl Options {
    pub fn bounded(limit: usize) -> Self {
        Self {
            limit,
            expected: None,
            allow_empty: false,
            clip_last_match: false,
        }
    }
}

/// The GAM reader's size field and final descriptor (bits 16..20 hold the cursor).
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct GamState {
    pub size: u32,
    pub flags: u32,
}

#[derive(Debug)]
pub struct Decoded {
    pub bytes: Vec<u8>,
    pub consumed: usize,
    /// Actual output length, including complete final tokens.
    pub declared: usize,
    pub gam: Option<GamState>,
}
#[derive(Debug, Clone, Copy)]
pub struct Info {
    pub consumed: usize,
    /// Actual output length, including complete final tokens.
    pub declared: usize,
    pub gam: Option<GamState>,
}

pub fn decode(format: Format, input: &[u8], options: Options) -> Result<Decoded> {
    let mut bytes = Vec::new();
    let info = walk(format, input, options, false, Some(&mut bytes))?;
    Ok(Decoded {
        bytes,
        consumed: info.consumed,
        declared: info.declared,
        gam: info.gam,
    })
}
/// Parse the entire stream without allocating a decoded buffer.
pub fn validate(format: Format, input: &[u8], options: Options) -> Result<Info> {
    walk(format, input, options, false, None)
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}
impl<'a> Reader<'a> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let end = self.pos.checked_add(N).ok_or(Error::Truncated)?;
        let bytes = self.data.get(self.pos..end).ok_or(Error::Truncated)?;
        self.pos = end;
        Ok(bytes.try_into().unwrap())
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take::<1>()?[0])
    }
    fn be32(&mut self) -> Result<usize> {
        Ok(u32::from_be_bytes(self.take()?) as usize)
    }
}
struct Output<'a> {
    bytes: Option<&'a mut Vec<u8>>,
    count: usize,
    size: usize,
    clip: bool,
}
impl Output<'_> {
    fn literal(&mut self, value: u8) {
        if let Some(buf) = self.bytes.as_mut() {
            buf.push(value)
        }
        self.count += 1;
    }
    fn copy(&mut self, distance: usize, len: usize) -> Result<()> {
        if distance == 0 || distance > self.count {
            return Err(Error::Distance);
        }
        let left = self.size - self.count;
        if len == 0 || (!self.clip && len > left) {
            return Err(Error::Overrun);
        }
        let n = len.min(left);
        if let Some(buf) = self.bytes.as_mut() {
            // Read each byte after the previous write for overlapping runs.
            for _ in 0..n {
                buf.push(buf[buf.len() - distance]);
            }
        }
        self.count += n;
        Ok(())
    }
}

fn walk(
    f: Format,
    data: &[u8],
    opts: Options,
    alternate_layout: bool,
    bytes: Option<&mut Vec<u8>>,
) -> Result<Info> {
    use Format::*;
    if matches!(
        f,
        Kosinski | Saxman | TokenLzss | Gam | Enigma | Nemesis | FlaggedLz
    ) {
        return streams::unpack(f, data, opts, alternate_layout, bytes);
    }
    let mut src = Reader { data, pos: 0 };
    let header = src.take::<4>()?;
    let size = match f {
        Lz10 | Lz11 => {
            if header[0] != if f == Lz10 { 0x10 } else { 0x11 } {
                return Err(Error::Header);
            }
            let n = (u32::from_le_bytes(header) >> 8) as usize;
            if n == 0 && f == Lz11 {
                u32::from_le_bytes(src.take()?) as usize
            } else {
                n
            }
        }
        _ => {
            let magic = match f {
                Yaz0 => b"Yaz0",
                Mio0 => b"MIO0",
                Yay0 => b"Yay0",
                Vpk0 => b"vpk0",
                _ => unreachable!(),
            };
            if &header != magic {
                return Err(Error::Header);
            }
            src.be32()?
        }
    };
    if size > opts.limit
        || (size == 0 && !opts.allow_empty)
        || opts.expected.is_some_and(|n| n != size)
    {
        return Err(Error::Size);
    }
    let mut out = Output {
        bytes,
        count: 0,
        size,
        clip: opts.clip_last_match,
    };
    if let Some(buf) = out.bytes.as_mut() {
        buf.try_reserve_exact(size).map_err(|_| Error::Allocation)?
    }
    let consumed = match f {
        Kosinski | Saxman | TokenLzss | Gam | Enigma | Nemesis | FlaggedLz => unreachable!(),
        Vpk0 => vpk::unpack(&mut src, &mut out)?,
        Mio0 | Yay0 => split(f, &mut src, &mut out, alternate_layout)?,
        Yaz0 | Lz10 | Lz11 => {
            if f == Yaz0 {
                src.take::<8>()?;
            }
            while out.count < size {
                let flags = src.byte()?;
                for bit in (0..8).rev() {
                    if out.count == size {
                        break;
                    }
                    if (flags & (1 << bit) != 0) == (f == Yaz0) {
                        out.literal(src.byte()?);
                        continue;
                    }
                    let pair = u16::from_be_bytes(src.take()?) as usize;
                    let prefix = pair >> 12;
                    let (length, offset) = match (f, prefix) {
                        (Yaz0, 0) => (18 + src.byte()? as usize, pair),
                        (Yaz0, _) => (prefix + 2, pair),
                        (Lz10, _) => (prefix + 3, pair),
                        (Lz11, 0) => (
                            (pair >> 4) + 0x11,
                            ((pair & 15) << 8) | src.byte()? as usize,
                        ),
                        (Lz11, 1) => {
                            let tail = u16::from_be_bytes(src.take()?) as usize;
                            ((((pair & 4095) << 4) | (tail >> 12)) + 0x111, tail)
                        }
                        _ => (prefix + 1, pair),
                    };
                    out.copy((offset & 4095) + 1, length)?;
                }
            }
            src.pos
        }
    };
    Ok(Info {
        declared: size,
        gam: None,
        consumed,
    })
}

fn split(f: Format, control: &mut Reader, out: &mut Output, byte_flags: bool) -> Result<usize> {
    let mut links = Reader {
        data: control.data,
        pos: control.be32()?,
    };
    let mut raw = Reader {
        data: control.data,
        pos: control.be32()?,
    };
    for start in [links.pos, raw.pos] {
        if start < 16 || start > control.data.len() {
            return Err(Error::Header);
        }
    }
    // Some archives store only the flag bytes used, without word padding.
    // Keep the independent link and literal readers on the full input slice.
    if byte_flags {
        control.data = &control.data[..links.pos];
    }
    while out.count < out.size {
        let (flags, width) = if byte_flags {
            (u32::from(control.byte()?), 8)
        } else {
            (u32::from_be_bytes(control.take()?), 32)
        };
        for bit in (0..width).rev() {
            if out.count == out.size {
                break;
            }
            if flags & (1 << bit) != 0 {
                out.literal(raw.byte()?);
                continue;
            }
            let pair = u16::from_be_bytes(links.take()?) as usize;
            let count = match (f, pair >> 12) {
                (Format::Mio0, n) => n + 3,
                (_, 0) => 18 + raw.byte()? as usize,
                (_, n) => n + 2,
            };
            out.copy((pair & 4095) + 1, count)?;
        }
    }
    Ok(control.pos.max(links.pos).max(raw.pos))
}
