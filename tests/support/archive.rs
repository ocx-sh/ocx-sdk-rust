//! Builders for the release archives the fixture server serves.
//!
//! The tar and zip writers are hand-rolled so they compile on every target (the `tar` crate is a Unix-only
//! dependency) and can write the malformed shapes a library would refuse.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use flate2::{Compression, Crc, write::GzEncoder};

/// One archive member.
pub enum Entry {
    File {
        path: String,
        content: Vec<u8>,
    },
    /// A symlink member; only the tar reader, which is not built on Windows, has to ignore one.
    #[cfg(unix)]
    Symlink {
        path: String,
        target: String,
    },
}

/// A `.tar.gz` holding `binary` as the single member `ocx`.
pub fn tar_gz_with_binary(binary: &Path, dest: &Path) -> PathBuf {
    let content = std::fs::read(binary).expect("the binary to pack");
    tar_gz_with_entries(
        &[Entry::File {
            path: "ocx".to_owned(),
            content,
        }],
        dest,
    )
}

/// A `.tar.gz` holding the named members, each a `(path, kind, content)`.
pub fn tar_gz_with_entries(entries: &[Entry], dest: &Path) -> PathBuf {
    let mut out = GzEncoder::new(File::create(dest).expect("create the archive"), Compression::fast());
    for entry in entries {
        match entry {
            Entry::File { path, content } => {
                out.write_all(&tar_header(path, b'0', content.len() as u64, ""))
                    .unwrap();
                out.write_all(content).unwrap();
                out.write_all(&vec![0; padding(content.len() as u64)]).unwrap();
            }
            #[cfg(unix)]
            Entry::Symlink { path, target } => out.write_all(&tar_header(path, b'2', 0, target)).unwrap(),
        }
    }
    out.write_all(&[0; 1024]).unwrap();
    out.finish().unwrap().sync_all().unwrap();
    dest.to_owned()
}

#[cfg(unix)]
/// A `.tar.gz` whose `ocx` member decompresses to `size` zero bytes, written without holding them in memory.
pub fn tar_gz_with_zero_member(size: u64, dest: &Path) -> PathBuf {
    let mut out = GzEncoder::new(File::create(dest).expect("create the archive"), Compression::fast());
    out.write_all(&tar_header("ocx", b'0', size, "")).unwrap();
    let chunk = vec![0u8; 1024 * 1024];
    let mut left = size;
    while left > 0 {
        let take = left.min(chunk.len() as u64) as usize;
        out.write_all(chunk.get(..take).unwrap_or_default()).unwrap();
        left -= take as u64;
    }
    out.write_all(&vec![0; padding(size)]).unwrap();
    out.write_all(&[0; 1024]).unwrap();
    out.finish().unwrap().sync_all().unwrap();
    dest.to_owned()
}

/// A `.zip` holding `binary` as the single stored member `ocx.exe`.
pub fn zip_with_binary(binary: &Path, dest: &Path) -> PathBuf {
    let content = std::fs::read(binary).expect("the binary to pack");
    zip_with_entries(&[("ocx.exe", &content)], dest)
}

/// A `.zip` of stored members, names written verbatim: a duplicate, a traversal name and a `dir/` entry are
/// representable, which a zip library would refuse to write.
pub fn zip_with_entries(entries: &[(&str, &[u8])], dest: &Path) -> PathBuf {
    let mut bytes = Vec::new();
    let mut central = Vec::new();
    for (name, content) in entries {
        let mut crc = Crc::new();
        crc.update(content);
        let (crc, size, name) = (crc.sum(), content.len() as u32, name.as_bytes());
        let common = |out: &mut Vec<u8>| {
            out.extend_from_slice(&20u16.to_le_bytes()); // version needed
            out.extend_from_slice(&0u16.to_le_bytes()); // flags
            out.extend_from_slice(&0u16.to_le_bytes()); // method: stored
            out.extend_from_slice(&0u16.to_le_bytes()); // time
            out.extend_from_slice(&0x21u16.to_le_bytes()); // date: 1980-01-01
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes()); // compressed
            out.extend_from_slice(&size.to_le_bytes()); // uncompressed
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra length
        };
        let offset = bytes.len() as u32;
        bytes.extend_from_slice(b"PK\x03\x04");
        common(&mut bytes);
        bytes.extend_from_slice(name);
        bytes.extend_from_slice(content);
        central.extend_from_slice(b"PK\x01\x02");
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        common(&mut central);
        central.extend_from_slice(&[0; 2 + 2 + 2 + 4]); // comment length, disk, internal attrs, external attrs
        central.extend_from_slice(&offset.to_le_bytes()); // local header offset
        central.extend_from_slice(name);
    }
    let central_at = bytes.len() as u32;
    let central_len = central.len() as u32;
    bytes.extend_from_slice(&central);
    bytes.extend_from_slice(b"PK\x05\x06");
    bytes.extend_from_slice(&[0; 4]); // disk numbers
    bytes.extend_from_slice(&(entries.len() as u16).to_le_bytes()); // entries on this disk
    bytes.extend_from_slice(&(entries.len() as u16).to_le_bytes()); // entries in total
    bytes.extend_from_slice(&central_len.to_le_bytes());
    bytes.extend_from_slice(&central_at.to_le_bytes());
    bytes.extend_from_slice(&0u16.to_le_bytes()); // comment length
    std::fs::write(dest, bytes).expect("write the zip");
    dest.to_owned()
}

/// Lower-case hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest as _, Sha256};
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn padding(size: u64) -> usize {
    ((512 - size % 512) % 512) as usize
}

/// A 512-byte ustar header. The name is written verbatim, so `../ocx` and `/ocx` are representable.
fn tar_header(name: &str, kind: u8, size: u64, link: &str) -> [u8; 512] {
    let mut header = [0u8; 512];
    let mut put = |at: usize, text: &str| {
        let field = header
            .get_mut(at..at + text.len())
            .expect("every ustar field lies inside the header");
        field.copy_from_slice(text.as_bytes());
    };
    assert!(name.len() <= 100 && link.len() <= 100, "ustar fields hold 100 bytes");
    put(0, name);
    put(100, "0000644\0");
    put(108, "0000000\0");
    put(116, "0000000\0");
    put(124, &format!("{size:011o}\0"));
    put(136, "00000000000\0");
    put(148, "        "); // the checksum field counts as spaces while summing
    put(156, &(kind as char).to_string());
    put(157, link);
    put(257, "ustar\0");
    put(263, "00");
    let sum: u32 = header.iter().map(|byte| u32::from(*byte)).sum();
    header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    header
}
