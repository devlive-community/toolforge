use std::io::{self, BufReader, Read};

use bytes::Bytes;
use parquet::errors::{ParquetError, Result};
use parquet::file::reader::{ChunkReader, Length};
use tf_plugin_api::{PluginError, PluginResult};
use tf_plugin_guest::net;

const CHUNK_BYTES: usize = 4 * 1024 * 1024;
const MAX_FOOTER_BYTES: usize = 8 * 1024 * 1024;
const MAX_RANGE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone)]
pub struct Source {
    path: String,
    size: u64,
    pub footer_length: usize,
}

impl Source {
    pub fn open(path: String) -> PluginResult<Self> {
        let size = net::file_size(&path)?;
        if size < 12 {
            return Err(PluginError::new("parquet.bad_magic"));
        }
        let head = net::read_file(&path, 0, 4)?;
        let tail = net::read_file(&path, size - 8, 8)?;
        let Ok(tail) = <[u8; 8]>::try_from(tail) else {
            return Err(PluginError::new("parquet.truncated"));
        };
        let (length, magic) = tail.split_at(4);
        if head == b"PARE" || magic == b"PARE" {
            return Err(PluginError::new("parquet.encrypted"));
        }
        if head != b"PAR1" || magic != b"PAR1" {
            return Err(PluginError::new("parquet.bad_magic"));
        }
        let footer_length =
            u32::from_le_bytes(length.try_into().expect("four footer bytes")) as usize;
        if footer_length > MAX_FOOTER_BYTES || footer_length as u64 > size - 12 {
            return Err(PluginError::new("parquet.bad_footer"));
        }
        Ok(Self {
            path,
            size,
            footer_length,
        })
    }
}

impl Length for Source {
    fn len(&self) -> u64 {
        self.size
    }
}

pub struct RangeRead {
    source: Source,
    offset: u64,
}

impl Read for RangeRead {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let length = (self.source.size - self.offset).min(buf.len().min(CHUNK_BYTES) as u64) as u32;
        if length == 0 {
            return Ok(0);
        }
        let bytes = net::read_file(&self.source.path, self.offset, length)
            .map_err(|err| io::Error::other(err.code))?;
        if bytes.is_empty() {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        buf[..bytes.len()].copy_from_slice(&bytes);
        self.offset += bytes.len() as u64;
        Ok(bytes.len())
    }
}

impl ChunkReader for Source {
    type T = BufReader<RangeRead>;

    fn get_read(&self, start: u64) -> Result<Self::T> {
        if start > self.size {
            return Err(ParquetError::EOF("Offset outside file".into()));
        }
        Ok(BufReader::with_capacity(
            64 * 1024,
            RangeRead {
                source: self.clone(),
                offset: start,
            },
        ))
    }

    fn get_bytes(&self, start: u64, length: usize) -> Result<Bytes> {
        if length > MAX_RANGE_BYTES || length as u64 > self.size.saturating_sub(start) {
            return Err(ParquetError::General(
                "Parquet read range exceeds limit".into(),
            ));
        }
        let mut range = self.get_read(start)?;
        let mut data = vec![0; length];
        range.read_exact(&mut data)?;
        Ok(data.into())
    }
}
