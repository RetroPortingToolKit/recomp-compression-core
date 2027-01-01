//! Streams whose decoded extent is known only after walking their tokens.
use super::{Error, Format, Info, Options, Output, Reader, Result};
use alloc::vec::Vec;

impl Output<'_> {
    // Grow only when a complete token fits. Validation walks the same bounds.
    fn room(&mut self, n: usize) -> Result<()> {
        if n > self.size - self.count {
            return Err(Error::Overrun);
        }
        if let Some(buf) = self.bytes.as_mut() {
            buf.try_reserve(n).map_err(|_| Error::Allocation)?;
        }
        Ok(())
    }
    fn put(&mut self, value: u8) -> Result<()> {
        self.room(1)?;
        self.literal(value);
        Ok(())
    }
    fn repeat(&mut self, distance: usize, n: usize) -> Result<()> {
        self.room(n)?;
        self.copy(distance, n)
    }
}

pub(super) fn unpack(
    format: Format,
    data: &[u8],
    opts: Options,
    full_window: bool,
    bytes: Option<&mut Vec<u8>>,
) -> Result<Info> {
    if opts.clip_last_match {
        return Err(Error::Argument);
    }
    let mut src = Reader { data, pos: 0 };
    let mut out = Output {
        bytes,
        count: 0,
        size: opts.limit,
        clip: false,
    };
    let gam = match format {
        Format::Kosinski => {
            kosinski(&mut src, &mut out)?;
            None
        }
        Format::Saxman => {
            saxman(&mut src, &mut out, full_window)?;
            None
        }
        Format::TokenLzss => {
            token_lzss(&mut src, &mut out)?;
            None
        }
        Format::Enigma => {
            enigma(&mut src, &mut out)?;
            None
        }
        Format::Nemesis => {
            nemesis(&mut src, &mut out)?;
            None
        }
        Format::FlaggedLz => {
            let size = opts.expected.ok_or(Error::Argument)?;
            if size == 0 || size > opts.limit {
                return Err(Error::Size);
            }
            out.size = size;
            flagged_lz(&mut src, &mut out)?;
            None
        }
        Format::Gam => Some(gam(&mut src, &mut out)?),
        _ => return Err(Error::Argument),
    };
    if (out.count == 0 && !opts.allow_empty) || opts.expected.is_some_and(|n| n != out.count) {
        return Err(Error::Size);
    }
    Ok(Info {
        declared: out.count,
        consumed: src.pos,
        gam,
    })
}

fn kosinski(src: &mut Reader, out: &mut Output) -> Result<()> {
    // The loader prefetches the next descriptor immediately on bit 16,
    // before the payload of the command that just consumed that bit.
    let mut flags = u16::from_le_bytes(src.take()?);
    let mut left = 16;
    let mut bit = |r: &mut Reader| -> Result<usize> {
        let v = flags & 1;
        flags >>= 1;
        left -= 1;
        if left == 0 {
            flags = u16::from_le_bytes(r.take()?);
            left = 16;
        }
        Ok(v as usize)
    };
    loop {
        if bit(src)? != 0 {
            out.put(src.byte()?)?;
            continue;
        }
        if bit(src)? == 0 {
            let len = 2 + 2 * bit(src)? + bit(src)?;
            out.repeat(256 - src.byte()? as usize, len)?;
        } else {
            let [lo, hi] = src.take()?;
            let distance = 8192 - (((hi as usize & 248) << 5) | lo as usize);
            let len = match hi & 7 {
                0 => match src.byte()? {
                    0 => return Ok(()),
                    1 => continue,
                    n => 1 + n as usize,
                },
                n => 2 + n as usize,
            };
            out.repeat(distance, len)?;
        }
    }
}

fn saxman(src: &mut Reader, out: &mut Output, full_window: bool) -> Result<()> {
    while src.pos < src.data.len() {
        let flags = src.byte()?;
        for i in 0..8 {
            if src.pos == src.data.len() {
                return Ok(());
            }
            let a = src.byte()?;
            if flags & (1 << i) != 0 {
                out.put(a)?;
                continue;
            }
            // The size-delimited reader stops even in the middle of a pair.
            if src.pos == src.data.len() {
                return Ok(());
            }
            let b = src.byte()? as usize;
            let offset = (a as usize | ((b & 240) << 4)) + 0x12;
            let mut distance = out.count.wrapping_sub(offset) & 4095;
            if distance == 0 {
                if !full_window {
                    return Err(Error::Distance);
                }
                distance = 4096;
            }
            let n = (b & 15) + 3;
            out.room(n)?;
            let zeros = distance.saturating_sub(out.count).min(n);
            for _ in 0..zeros {
                out.literal(0);
            }
            if n > zeros {
                out.copy(distance, n - zeros)?;
            }
        }
    }
    Ok(())
}

fn token_lzss(src: &mut Reader, out: &mut Output) -> Result<()> {
    let header = src.be32()?;
    let param = header >> 24;
    if param >= 32 {
        return Err(Error::Header);
    }
    let tokens = (header & 0xffffff) + 1;
    if tokens > out.size {
        return Err(Error::Size);
    }
    let bits = 7 - (param & 7);
    let mask = (1 << bits) - 1;
    let threshold = if mask >= 31 { 19 } else { mask / 2 };
    let mut flags = 0;
    for i in 0..tokens {
        if i % 8 == 0 {
            flags = src.byte()?;
        }
        if flags & 1 != 0 {
            out.put(src.byte()?)?;
        } else {
            let pair = u16::from_be_bytes(src.take()?) as usize;
            let code = pair & mask;
            let len = 3 + code.min(threshold) + (code.saturating_sub(threshold) << (param >> 3));
            out.repeat(pair >> bits, len)?;
        }
        flags >>= 1;
    }
    Ok(())
}

// The archive supplies the exact output extent. A set bit selects a
// backward reference. The first byte packs the high distance and length.
fn flagged_lz(src: &mut Reader, out: &mut Output) -> Result<()> {
    while out.count < out.size {
        let flags = u16::from_le_bytes(src.take()?);
        for bit in 0..16 {
            if out.count == out.size {
                break;
            }
            if flags & (1 << bit) == 0 {
                out.put(src.byte()?)?;
            } else {
                let [hi, lo] = src.take()?;
                let distance = ((hi as usize & 0xf0) << 4) | lo as usize;
                let length = (hi as usize & 15) + 1;
                if length < 2 {
                    return Err(Error::Header);
                }
                out.repeat(distance, length)?;
            }
        }
    }
    if src.pos != src.data.len() {
        return Err(Error::Size);
    }
    Ok(())
}

fn gam(src: &mut Reader, out: &mut Output) -> Result<super::GamState> {
    if &src.take::<4>()? != b"GAM\0" {
        return Err(Error::Header);
    }
    let [a, b, c, d] = src.take()?;
    // Both middle contributions occupy bits 8..15 in this format.
    let size = u32::from_le_bytes([a, b | d, c, 0]);
    if size == 0 || size as usize > out.size {
        return Err(Error::Size);
    }
    let mut flags = u16::from_le_bytes(src.take()?);
    let mut bit = 0;
    while out.count < size as usize {
        if flags & (1 << bit) == 0 {
            out.put(src.byte()?)?;
        } else {
            let [distance, length] = src.take()?;
            out.repeat(distance as usize, length as usize)?;
        }
        bit += 1;
        if bit == 16 {
            flags = u16::from_le_bytes(src.take()?);
            bit = 0;
        }
    }
    Ok(super::GamState {
        size,
        flags: flags as u32 | bit << 16,
    })
}

// Both tile formats consume a byte at a time, most significant bit first.
#[derive(Default)]
struct Bits {
    byte: u8,
    left: u8,
}
impl Bits {
    fn take(&mut self, src: &mut Reader, width: u8) -> Result<u16> {
        let mut value = 0;
        for _ in 0..width {
            if self.left == 0 {
                self.byte = src.byte()?;
                self.left = 8;
            }
            self.left -= 1;
            value = (value << 1) | ((self.byte >> self.left) & 1) as u16;
        }
        Ok(value)
    }
}

fn enigma(src: &mut Reader, out: &mut Output) -> Result<()> {
    let [width, flags] = src.take()?;
    if width > 11 || flags > 31 {
        return Err(Error::Header);
    }
    let mut inc = u16::from_be_bytes(src.take()?);
    let common = u16::from_be_bytes(src.take()?);
    let mut bits = Bits::default();
    let literal = |b: &mut Bits, r: &mut Reader| -> Result<u16> {
        let mut value = 0;
        for bit in (0..5).rev() {
            if flags & (1 << bit) != 0 {
                value |= b.take(r, 1)? << (bit + 11);
            }
        }
        Ok(value | b.take(r, width)?)
    };
    loop {
        let kind = if bits.take(src, 1)? == 0 {
            bits.take(src, 1)?
        } else {
            2 + bits.take(src, 2)?
        };
        let n = bits.take(src, 4)? as usize + 1;
        if kind == 5 && n == 16 {
            return Ok(());
        }
        out.room(2 * n)?;
        let mut word = match kind {
            0 => inc,
            1 => common,
            _ => literal(&mut bits, src)?,
        };
        for i in 0..n {
            let [a, b] = word.to_be_bytes();
            out.literal(a);
            out.literal(b);
            word = match kind {
                0 | 3 => word.wrapping_add(1),
                4 => word.wrapping_sub(1),
                5 if i + 1 < n => literal(&mut bits, src)?,
                _ => word,
            };
        }
        if kind == 0 {
            inc = word;
        }
    }
}

fn nemesis(src: &mut Reader, out: &mut Output) -> Result<()> {
    let header = u16::from_be_bytes(src.take()?);
    let size = (header as usize & 0x7fff) * 32;
    if size > out.size {
        return Err(Error::Size);
    }
    let mut palette = 0;
    let mut table = [[None; 256]; 9];
    loop {
        let desc = src.byte()?;
        if desc == 255 {
            break;
        }
        if desc & 128 != 0 {
            palette = desc & 15;
            continue;
        }
        let len = (desc & 15) as usize;
        let code = src.byte()? as usize;
        if !(1..=8).contains(&len) || code >= 1 << len || table[len][code].is_some() {
            return Err(Error::Tree);
        }
        table[len][code] = Some((desc & 0x70) | palette);
    }
    out.room(size)?;
    let mut bits = Bits::default();
    let mut high = None;
    while out.count < size {
        let mut code = 0;
        let mut run = None;
        for (len, row) in table.iter().enumerate().skip(1) {
            code = code * 2 + bits.take(src, 1)? as usize;
            if len == 6 && code == 63 {
                run = Some(bits.take(src, 7)? as u8);
                break;
            }
            if row[code].is_some() {
                run = row[code];
                break;
            }
        }
        let run = run.ok_or(Error::Tree)?;
        let color = run & 15;
        // Stop at the last complete tile even when a run has spare nibbles.
        for _ in 0..=(run >> 4) {
            if let Some(upper) = high.take() {
                out.literal(upper | color);
                if out.count == size {
                    break;
                }
            } else {
                high = Some(color << 4);
            }
        }
    }
    if header & 0x8000 != 0 {
        if let Some(buf) = out.bytes.as_mut() {
            for i in 4..size {
                buf[i] ^= buf[i - 4];
            }
        }
    }
    Ok(())
}
