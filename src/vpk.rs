use super::{Error, Output, Reader, Result};

struct Bits<'a, 'b> {
    src: &'a mut Reader<'b>,
    current: u8,
    left: u8,
}
impl Bits<'_, '_> {
    fn read(&mut self, n: u8) -> Result<u32> {
        let mut v = 0;
        for _ in 0..n {
            if self.left == 0 {
                self.current = self.src.byte()?;
                self.left = 8;
            }
            self.left -= 1;
            v = (v << 1) | u32::from((self.current >> self.left) & 1);
        }
        Ok(v)
    }
}

#[derive(Clone, Copy)]
enum Node {
    Leaf(u8),
    Fork(u16, u16),
}
struct Tree {
    nodes: [Node; 511],
    root: u16,
}
impl Tree {
    fn read(bits: &mut Bits) -> Result<Self> {
        let mut nodes = [Node::Leaf(0); 511];
        let mut stack = [0u16; 256];
        let mut depth = 0;
        for (i, node) in nodes.iter_mut().enumerate() {
            *node = if bits.read(1)? == 0 {
                let width = bits.read(8)? as u8;
                if width > 32 || depth == stack.len() {
                    return Err(Error::Tree);
                }
                Node::Leaf(width)
            } else {
                if depth == 1 {
                    return Ok(Self {
                        nodes,
                        root: stack[0],
                    });
                }
                if depth < 2 {
                    return Err(Error::Tree);
                }
                depth -= 2;
                Node::Fork(stack[depth], stack[depth + 1])
            };
            stack[depth] = i as u16;
            depth += 1;
        }
        Err(Error::Tree)
    }
    fn value(&self, bits: &mut Bits) -> Result<u32> {
        let mut i = self.root;
        for _ in 0..256 {
            match self.nodes[i as usize] {
                Node::Leaf(width) => return bits.read(width),
                Node::Fork(a, b) => i = if bits.read(1)? == 0 { a } else { b },
            }
        }
        Err(Error::Tree)
    }
}

pub(super) fn unpack(src: &mut Reader, out: &mut Output) -> Result<usize> {
    let method = src.byte()?;
    if method > 1 {
        return Err(Error::Header);
    }
    let mut bits = Bits {
        src,
        current: 0,
        left: 0,
    };
    let offsets = Tree::read(&mut bits)?;
    let lengths = Tree::read(&mut bits)?;
    while out.count < out.size {
        if bits.read(1)? == 0 {
            out.literal(bits.read(8)? as u8);
            continue;
        }
        let value = offsets.value(&mut bits)?;
        let distance = if method == 0 {
            value as usize
        } else {
            let (q, r) = if value <= 2 {
                (offsets.value(&mut bits)?, value + 1)
            } else {
                (value, 0)
            };
            usize::try_from(
                (u64::from(q) * 4 + u64::from(r))
                    .checked_sub(8)
                    .ok_or(Error::Distance)?,
            )
            .map_err(|_| Error::Distance)?
        };
        out.copy(distance, lengths.value(&mut bits)? as usize)?;
    }
    Ok(bits.src.pos)
}
