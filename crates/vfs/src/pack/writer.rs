//! DCPK pack writer.

use std::io::{self, Read, Write};

use crate::{
    pack::format::{
        Entry, FORMAT_VERSION, Header, INDEX_ALIGNMENT, Index, MAGIC, PackString, TRAILER_LEN,
        TRAILER_MAGIC, Trailer, encode_header, encode_index, encode_trailer,
    },
    path::{PathError, RelPath},
};

const COPY_BUFFER: u64 = 64 * 1024;

/// Writes a DCPK pack to an output.
#[derive(Debug)]
pub struct PackWriter<W> {
    out: W,
    pack_version: u32,
    offset: u64,
    entries: Vec<Entry>,
}

impl<W: Write> PackWriter<W> {
    /// Starts a pack.
    pub fn new(out: W, pack_version: u32) -> io::Result<Self> {
        if pack_version == 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }

        Ok(Self {
            out,
            pack_version,
            offset: 0,
            entries: Vec::new(),
        })
    }

    /// Adds one file from `reader`. `len` is the exact number of bytes to read.
    pub fn add_file<R: Read>(
        &mut self,
        path: impl AsRef<str>,
        len: u64,
        mut reader: R,
    ) -> io::Result<()> {
        let path = path.as_ref();
        let rel = RelPath::new(path)?;
        if rel.is_empty() {
            return Err(PathError::EmptyComponent.into());
        }

        for entry in &self.entries {
            let other = entry.path.as_str();
            if other == path {
                return Err(io::ErrorKind::AlreadyExists.into());
            }

            if is_prefix(other, path) || is_prefix(path, other) {
                return Err(io::ErrorKind::InvalidInput.into());
            }
        }

        if self.entries.len() == u32::MAX as usize {
            return Err(io::ErrorKind::InvalidInput.into());
        }

        let offset = self.offset;
        self.copy(&mut reader, len)?;
        self.entries.push(Entry {
            path: PackString::new(path),
            offset,
            len,
        });

        Ok(())
    }

    /// Writes the index, header, and trailer.
    pub fn finish(mut self) -> io::Result<W> {
        self.entries
            .sort_by(|left, right| left.path.as_str().cmp(right.path.as_str()));

        let data_len = self.offset;
        self.pad_to(INDEX_ALIGNMENT)?;
        let index_offset = self.offset;

        let index = Index {
            entries: self.entries,
        };
        let index_bytes = encode_index(&index)?;
        let index_size = index_bytes.len() as u64;
        self.out.write_all(&index_bytes)?;
        self.offset += index_size;

        let header = Header {
            magic: MAGIC,
            format_version: FORMAT_VERSION,
            header_len: 0,
            pack_version: self.pack_version,
            entry_count: index.entries.len() as u32,
            data_len,
            index_offset,
            index_size,
        };
        let header_len = encode_header(&header)?.len();
        let header_len =
            u32::try_from(header_len).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;

        let header = Header {
            header_len,
            ..header
        };
        let header_bytes = encode_header(&header)?;
        if header_bytes.len() != header_len as usize {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.out.write_all(&header_bytes)?;
        self.offset += header_len as u64;

        let trailer = Trailer {
            header_len,
            index_offset,
            index_size,
            format_version: FORMAT_VERSION,
            magic: TRAILER_MAGIC,
        };
        let trailer_bytes = encode_trailer(&trailer)?;
        if trailer_bytes.len() != TRAILER_LEN {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.out.write_all(&trailer_bytes)?;
        self.offset += TRAILER_LEN as u64;

        self.out.flush()?;
        Ok(self.out)
    }

    fn copy<R: Read>(&mut self, reader: &mut R, len: u64) -> io::Result<()> {
        let mut buffer = vec![0; COPY_BUFFER as usize];
        let mut remaining = len;
        while remaining > 0 {
            let count = remaining.min(COPY_BUFFER) as usize;
            reader.read_exact(&mut buffer[..count])?;
            self.out.write_all(&buffer[..count])?;
            self.offset += count as u64;
            remaining -= count as u64;
        }

        Ok(())
    }

    fn pad_to(&mut self, alignment: u64) -> io::Result<()> {
        let padding = (alignment - self.offset % alignment) % alignment;
        if padding > 0 {
            let zeros = [0_u8; 4096];
            let mut remaining = padding;
            while remaining > 0 {
                let count = remaining.min(zeros.len() as u64) as usize;
                self.out.write_all(&zeros[..count])?;
                remaining -= count as u64;
                self.offset += count as u64;
            }
        }

        Ok(())
    }
}

fn is_prefix(parent: &str, child: &str) -> bool {
    child
        .strip_prefix(parent)
        .is_some_and(|rest| rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::pack::format::{decode_header, decode_index, decode_trailer};

    fn write(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = PackWriter::new(Cursor::new(Vec::new()), 1).unwrap();
        for (path, data) in entries {
            writer.add_file(*path, data.len() as u64, *data).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    fn index_of(bytes: &[u8]) -> (Header, Index) {
        let (trailer, _) = decode_trailer(&bytes[bytes.len() - TRAILER_LEN..]).unwrap();
        let header_offset = bytes.len() as u64 - TRAILER_LEN as u64 - trailer.header_len as u64;
        let header = decode_header(&bytes[header_offset as usize..]).unwrap().0;
        let index_start = trailer.index_offset as usize;
        let index = decode_index(
            &bytes[index_start..index_start + trailer.index_size as usize],
            &header,
        )
        .unwrap();
        (header, index)
    }

    #[test]
    fn index_is_aligned_and_the_trailer_is_last() {
        let bytes = write(&[("a.txt", b"abc")]);

        assert_eq!(&bytes[bytes.len() - TRAILER_MAGIC.len()..], &TRAILER_MAGIC);
        let (trailer, consumed) =
            decode_trailer(&bytes[bytes.len() - TRAILER_LEN..]).expect("trailer reads");
        assert_eq!(consumed, TRAILER_LEN);
        assert_eq!(trailer.index_offset % INDEX_ALIGNMENT, 0);

        let header_offset = bytes.len() as u64 - TRAILER_LEN as u64 - trailer.header_len as u64;
        assert_eq!(trailer.index_offset + trailer.index_size, header_offset);
    }

    #[test]
    fn payloads_sit_back_to_back() {
        let bytes = write(&[("a.txt", b"abc"), ("b.txt", b"de")]);
        let (header, index) = index_of(&bytes);

        assert_eq!(header.data_len, 5);
        assert_eq!(
            index.entries[0].path.as_str(),
            "a.txt",
            "entries sort by path"
        );
        assert_eq!(index.entries[0].offset, 0);
        assert_eq!(index.entries[0].len, 3);
        assert_eq!(index.entries[1].offset, 3);
        assert_eq!(index.entries[1].len, 2);
        assert_eq!(&bytes[..5], b"abcde");
    }

    #[test]
    fn a_zero_content_version_is_rejected() {
        assert_eq!(
            PackWriter::new(Cursor::new(Vec::new()), 0)
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
    }
}
