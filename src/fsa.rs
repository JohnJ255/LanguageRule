//! Reader for the unnumbered, suffix-encoded CFSA2 subset used by the
//! reference dictionaries. Input is trusted, version-pinned build data,
//! never an upload. Offsets in the automaton are relative to its body.
use std::{fs, io, path::Path};

pub(crate) struct Fsa {
    file: Vec<u8>,
    pub root: usize,
}

pub(crate) struct Edge {
    pub label: u8,
    pub target: usize,
    pub terminal: bool,
}

impl Fsa {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = fs::read(path)?;
        if !file.starts_with(b"\\fsa\xc6\x00\x07\x20") || file.len() < 44 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                path.display().to_string(),
            ));
        }
        let mut fsa = Fsa { file, root: 0 };
        let root = fsa.edges(0).next().unwrap().target;
        fsa.root = root;
        Ok(fsa)
    }

    // Flag byte: NEXT LAST FINAL followed by a five-bit label index.
    // A zero index escapes a literal. Non-adjacent targets use unsigned LEB128.
    fn parse(&self, i: &mut usize) -> (u8, u8, usize) {
        let body = &self.file[40..];
        let flags = body[*i];
        *i += 1;
        let label = match flags & 31 {
            0 => {
                *i += 1;
                body[*i - 1]
            }
            n => self.file[8 + n as usize],
        };
        let mut dest = 0;
        if flags & 128 == 0 {
            let mut shift = 0;
            loop {
                let b = body[*i];
                *i += 1;
                dest |= ((b & 127) as usize) << shift;
                if b < 128 {
                    break;
                }
                shift += 7;
            }
        }
        (flags, label, dest)
    }

    pub fn edges(&self, mut offset: usize) -> impl Iterator<Item = Edge> + '_ {
        let mut last = false;
        std::iter::from_fn(move || {
            if last {
                return None;
            }
            let (flags, label, mut target) = self.parse(&mut offset);
            last = flags & 64 != 0;
            if flags & 128 != 0 {
                // NEXT is relative to the *end of the node*, not this arc.
                target = offset;
                if !last {
                    while self.parse(&mut target).0 & 64 == 0 {}
                }
            }
            Some(Edge {
                label,
                target,
                terminal: flags & 32 != 0,
            })
        })
    }

    pub fn follow(&self, bytes: &[u8]) -> Option<usize> {
        let mut node = self.root;
        for &b in bytes {
            node = self.edges(node).find(|e| e.label == b)?.target;
            if node == 0 {
                return None;
            }
        }
        Some(node)
    }

    fn collect(&self, node: usize, path: &mut Vec<u8>, out: &mut Vec<Vec<u8>>) {
        for edge in self.edges(node) {
            path.push(edge.label);
            if edge.terminal {
                out.push(path.clone());
            }
            if edge.target != 0 {
                self.collect(edge.target, path, out);
            }
            path.pop();
        }
    }

    pub fn suffixes(&self, key: &[u8], sep: u8) -> Vec<Vec<u8>> {
        let mut prefix = key.to_vec();
        prefix.push(sep);
        let mut out = Vec::new();
        if let Some(node) = self.follow(&prefix) {
            self.collect(node, &mut Vec::new(), &mut out);
        }
        out
    }
}

pub(crate) fn expand(key: &[u8], code: &[u8]) -> Option<Vec<u8>> {
    let (&count, suffix) = code.split_first()?;
    let remove = count.wrapping_sub(b'A');
    let keep = if remove == 255 {
        0
    } else {
        key.len().checked_sub(remove as usize)?
    };
    let mut bytes = key[..keep].to_vec();
    bytes.extend_from_slice(suffix);
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suffix_counts_include_the_tag_and_use_bytes() {
        assert_eq!(expand(b"root|AB", b"Ds").unwrap(), b"roots");
        assert_eq!(expand(b"abc", b"@xyz").unwrap(), b"xyz");
        assert!(expand(b"abc", b"F").is_none());
    }
}
