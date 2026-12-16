//! Single-member extraction of the `ocx` binary from a release archive.
//!
//! The archive comes from the network, so no entry path is ever joined to a directory: entries are iterated, one
//! regular file is matched by its exact name, and only its bytes are copied, through a bounded reader, to
//! `destination`. Symlinks, hard links, directories and every other entry are ignored and never extracted.

#[cfg(not(windows))]
use std::cell::Cell;
use std::fs::OpenOptions;
use std::io::{self, Read};
#[cfg(not(windows))]
use std::path::Component;
use std::path::Path;
#[cfg(not(windows))]
use std::rc::Rc;

use super::Error;
use super::seam::ArchiveKind;

/// The most decompressed bytes accepted from the `ocx` member.
const MEMBER_CAP: u64 = 512 * 1024 * 1024;
/// The most decompressed bytes read from a whole tar stream beyond the member: headers, padding, other members.
const SLACK_CAP: u64 = 64 * 1024 * 1024;
/// The most entries visited in one archive.
const ENTRY_CAP: usize = 10_000;

/// The member name in a `.tar.gz` and in a `.zip` release archive.
#[cfg(not(windows))]
const TAR_MEMBER: &str = "ocx";
const ZIP_MEMBER: &str = "ocx.exe";

/// What one extraction may read: the member, the whole decompressed stream, and the number of entries.
#[derive(Clone, Copy, Debug)]
struct Limits {
    member: u64,
    #[cfg_attr(windows, expect(dead_code, reason = "only the tar reader bounds the whole stream"))]
    total: u64,
    entries: usize,
}

impl Limits {
    const DEFAULT: Self = Self {
        member: MEMBER_CAP,
        total: MEMBER_CAP + SLACK_CAP,
        entries: ENTRY_CAP,
    };
}

/// Writes the one `ocx[.exe]` regular file of `archive` to `destination`.
pub(super) fn extract_binary(archive: &Path, kind: ArchiveKind, destination: &Path) -> Result<(), Error> {
    extract_limited(archive, kind, destination, Limits::DEFAULT)
}

fn extract_limited(archive: &Path, kind: ArchiveKind, destination: &Path, limits: Limits) -> Result<(), Error> {
    let file = std::fs::File::open(archive).map_err(|source| Error::Io {
        path: archive.to_owned(),
        source,
    })?;
    match kind {
        ArchiveKind::TarGz => extract_tar_gz(file, destination, limits),
        ArchiveKind::Zip => extract_zip(file, destination, limits),
    }
}

fn archive_error(reason: impl Into<String>, source: Option<io::Error>) -> Error {
    Error::Archive {
        reason: reason.into(),
        source,
    }
}

fn too_large(what: &str, limit: u64) -> Error {
    Error::TooLarge {
        what: what.to_owned(),
        limit,
    }
}

fn too_many_entries(limit: usize) -> Error {
    archive_error(format!("the archive holds more than {limit} entries"), None)
}

fn duplicate(member: &str) -> Error {
    archive_error(format!("the archive holds more than one `{member}` file"), None)
}

fn missing(member: &str) -> Error {
    archive_error(format!("the archive holds no `{member}` file"), None)
}

/// Copies at most `cap` bytes of `member` to `destination`; one more byte is [`Error::TooLarge`]. The bound counts
/// decompressed bytes, whatever size the archive declares. A failed copy leaves no file behind.
fn write_member(member: impl Read, name: &str, destination: &Path, cap: u64) -> Result<(), Error> {
    let io_error = |source| Error::Io {
        path: destination.to_owned(),
        source,
    };
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o755);
    let mut out = options.open(destination).map_err(io_error)?;
    let copied = io::copy(&mut member.take(cap.saturating_add(1)), &mut out);
    let outcome = match copied {
        Ok(copied) if copied > cap => Err(too_large(&format!("the `{name}` archive member"), cap)),
        Ok(_) => Ok(()),
        Err(source) => Err(archive_error(
            format!("the `{name}` member could not be read"),
            Some(source),
        )),
    };
    drop(out);
    if outcome.is_err() {
        let _ = std::fs::remove_file(destination);
        return outcome;
    }
    // The mode of a file that already existed, and the umask, do not apply the 0o755 above.
    #[cfg(unix)]
    std::fs::set_permissions(destination, std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(io_error)?;
    Ok(())
}

/// Passes at most `left` bytes through, then fails and records that the limit was what stopped the read.
#[cfg(not(windows))]
struct Capped<R> {
    inner: R,
    left: u64,
    tripped: Rc<Cell<bool>>,
}

#[cfg(not(windows))]
impl<R: Read> Read for Capped<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buffer)?;
        match self.left.checked_sub(read as u64) {
            Some(left) => self.left = left,
            None => {
                self.tripped.set(true);
                return Err(io::Error::other("the decompressed archive passed its size limit"));
            }
        }
        Ok(read)
    }
}

#[cfg(not(windows))]
fn extract_tar_gz(file: std::fs::File, destination: &Path, limits: Limits) -> Result<(), Error> {
    let tripped = Rc::new(Cell::new(false));
    let stream = Capped {
        inner: flate2::read::GzDecoder::new(file),
        left: limits.total,
        tripped: Rc::clone(&tripped),
    };
    let result = scan_tar(stream, destination, limits);
    if tripped.get() {
        let _ = std::fs::remove_file(destination);
        return Err(too_large("the decompressed archive", limits.total));
    }
    result
}

#[cfg(not(windows))]
fn scan_tar(stream: impl Read, destination: &Path, limits: Limits) -> Result<(), Error> {
    let corrupt = |source| archive_error("the archive cannot be read as tar.gz", Some(source));
    let mut archive = tar::Archive::new(stream);
    let mut matched = false;
    for (visited, entry) in archive.entries().map_err(corrupt)?.enumerate() {
        if visited >= limits.entries {
            let _ = std::fs::remove_file(destination);
            return Err(too_many_entries(limits.entries));
        }
        let entry = entry.map_err(corrupt)?;
        // Only a regular file named `ocx`, a leading `.` dropped, counts: `./ocx` matches; `bin/ocx`, `../ocx`, `/ocx`,
        // a symlink and a directory do not.
        let path = entry.path().map_err(corrupt)?;
        if !entry.header().entry_type().is_file()
            || !path
                .components()
                .filter(|part| *part != Component::CurDir)
                .eq([Component::Normal(TAR_MEMBER.as_ref())])
        {
            continue;
        }
        if matched {
            let _ = std::fs::remove_file(destination);
            return Err(duplicate(TAR_MEMBER));
        }
        matched = true;
        write_member(entry, TAR_MEMBER, destination, limits.member)?;
    }
    if matched { Ok(()) } else { Err(missing(TAR_MEMBER)) }
}

#[cfg(windows)]
fn extract_tar_gz(_file: std::fs::File, _destination: &Path, _limits: Limits) -> Result<(), Error> {
    Err(archive_error("tar.gz archives are not read on Windows", None))
}

/// The entry count the end-of-central-directory record declares, `None` when no such record ends the file.
fn declared_entries(file: &mut std::fs::File) -> io::Result<Option<u64>> {
    use std::io::{Seek as _, SeekFrom};
    // The record is 22 bytes plus a comment of at most 65535 bytes.
    const WINDOW: u64 = 22 + 0xFFFF;
    let length = file.seek(SeekFrom::End(0))?;
    file.seek(SeekFrom::Start(length.saturating_sub(WINDOW)))?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail)?;
    let count = tail
        .windows(4)
        .rposition(|window| window == b"PK\x05\x06")
        .and_then(|at| tail.get(at + 10..at + 12)?.try_into().ok())
        .map(|bytes| u64::from(u16::from_le_bytes(bytes)));
    file.seek(SeekFrom::Start(0))?;
    Ok(count)
}

fn extract_zip(mut file: std::fs::File, destination: &Path, limits: Limits) -> Result<(), Error> {
    let corrupt =
        |source: zip::result::ZipError| archive_error(format!("the archive cannot be read as zip: {source}"), None);
    let declared = declared_entries(&mut file)
        .map_err(|source| archive_error("the archive cannot be read as zip", Some(source)))?;
    let mut archive = zip::ZipArchive::new(file).map_err(corrupt)?;
    // The zip reader keeps one entry per name, so a repeated name is visible only as a count that does not add up.
    if declared.is_some_and(|declared| declared != archive.len() as u64) {
        return Err(archive_error("the archive lists the same name more than once", None));
    }
    if archive.len() > limits.entries {
        return Err(too_many_entries(limits.entries));
    }
    let mut matched = false;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(corrupt)?;
        // Only a regular file named exactly `ocx.exe` counts; a directory, a symlink and `../ocx.exe` do not.
        if entry.name().map_err(corrupt)? != ZIP_MEMBER || !entry.is_file() || entry.is_symlink() {
            continue;
        }
        if matched {
            let _ = std::fs::remove_file(destination);
            return Err(duplicate(ZIP_MEMBER));
        }
        matched = true;
        write_member(entry, ZIP_MEMBER, destination, limits.member)?;
    }
    if matched { Ok(()) } else { Err(missing(ZIP_MEMBER)) }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tempfile::TempDir;

    use super::*;
    use crate::bootstrap::support::archive::{zip_with_binary, zip_with_entries};

    fn is_archive_error(result: &Result<(), Error>) -> bool {
        matches!(result, Err(Error::Archive { .. }))
    }

    fn limits(member: u64) -> Limits {
        Limits {
            member,
            total: member + 64 * 1024,
            entries: 100,
        }
    }

    #[cfg(not(windows))]
    mod tar_gz {
        use std::os::unix::fs::PermissionsExt as _;

        use tar::EntryType;

        use super::*;

        /// `(name, type, content or link target)`; the header is written by hand so a traversal name is representable.
        fn tar_gz(work: &TempDir, members: &[(&str, EntryType, &[u8])]) -> PathBuf {
            let path = work.path().join("a.tar.gz");
            let encoder =
                flate2::write::GzEncoder::new(std::fs::File::create(&path).unwrap(), flate2::Compression::fast());
            let mut builder = tar::Builder::new(encoder);
            for (name, kind, content) in members {
                let mut header = tar::Header::new_gnu();
                header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
                header.set_entry_type(*kind);
                header.set_mode(0o644);
                let data: &[u8] = if kind.is_file() { content } else { &[] };
                if kind.is_symlink() || kind.is_hard_link() {
                    header.set_link_name(std::str::from_utf8(content).unwrap()).unwrap();
                }
                header.set_size(data.len() as u64);
                header.set_cksum();
                builder.append(&header, data).unwrap();
            }
            builder.into_inner().unwrap().finish().unwrap();
            path
        }

        fn run_limited(
            work: &TempDir,
            members: &[(&str, EntryType, &[u8])],
            limits: Limits,
        ) -> (Result<(), Error>, PathBuf) {
            let archive = tar_gz(work, members);
            let out = work.path().join("out");
            (extract_limited(&archive, ArchiveKind::TarGz, &out, limits), out)
        }

        fn run(work: &TempDir, members: &[(&str, EntryType, &[u8])], cap: u64) -> (Result<(), Error>, PathBuf) {
            run_limited(work, members, limits(cap))
        }

        #[test]
        fn one_regular_member_is_written_with_mode_0755() {
            let work = TempDir::new().unwrap();
            let (result, out) = run(&work, &[("ocx", EntryType::Regular, b"binary")], 1024);
            result.unwrap();
            assert_eq!(std::fs::read(&out).unwrap(), b"binary");
            assert_eq!(std::fs::metadata(&out).unwrap().permissions().mode() & 0o777, 0o755);
        }

        #[test]
        fn a_leading_dot_slash_still_names_the_member() {
            let work = TempDir::new().unwrap();
            let (result, out) = run(&work, &[("./ocx", EntryType::Regular, b"binary")], 1024);
            result.unwrap();
            assert_eq!(std::fs::read(&out).unwrap(), b"binary");
        }

        #[test]
        fn zero_matches_is_an_archive_error() {
            let work = TempDir::new().unwrap();
            let (result, out) = run(&work, &[("README", EntryType::Regular, b"x")], 1024);
            assert!(is_archive_error(&result), "{result:?}");
            assert!(!out.exists());
        }

        #[test]
        fn nested_and_traversal_names_do_not_match() {
            let work = TempDir::new().unwrap();
            let members: [(&str, EntryType, &[u8]); 3] = [
                ("bin/ocx", EntryType::Regular, b"x"),
                ("../ocx", EntryType::Regular, b"x"),
                ("/ocx", EntryType::Regular, b"x"),
            ];
            let (result, out) = run(&work, &members, 1024);
            assert!(is_archive_error(&result), "{result:?}");
            assert!(!out.exists());
        }

        #[test]
        fn two_regular_matches_are_an_archive_error_and_leave_no_file() {
            let work = TempDir::new().unwrap();
            let member: (&str, EntryType, &[u8]) = ("ocx", EntryType::Regular, b"one");
            let (result, out) = run(&work, &[member, member], 1024);
            assert!(is_archive_error(&result), "{result:?}");
            assert!(!out.exists());
        }

        #[test]
        fn entries_that_are_not_regular_files_are_ignored_and_never_extracted() {
            let others: [(&str, EntryType, &[u8]); 4] = [
                ("ocx", EntryType::Symlink, b"/etc/passwd"),
                ("ocx", EntryType::Link, b"other"),
                ("ocx/", EntryType::Directory, b""),
                ("ocx", EntryType::Char, b""),
            ];
            for other in others {
                // Alone, the entry is no match.
                let work = TempDir::new().unwrap();
                let (result, out) = run(&work, &[other], 1024);
                assert!(is_archive_error(&result), "{other:?}: {result:?}");
                assert!(!out.exists(), "{other:?}");
                // Beside a regular `ocx`, in either order, it changes nothing.
                let regular: (&str, EntryType, &[u8]) = ("ocx", EntryType::Regular, b"binary");
                for members in [[other, regular], [regular, other]] {
                    let work = TempDir::new().unwrap();
                    let (result, out) = run(&work, &members, 1024);
                    result.unwrap();
                    assert_eq!(std::fs::read(&out).unwrap(), b"binary", "{other:?}");
                }
            }
        }

        #[test]
        fn a_member_over_the_cap_is_too_large_and_leaves_no_file() {
            let work = TempDir::new().unwrap();
            let (result, out) = run(&work, &[("ocx", EntryType::Regular, &[0; 9])], 8);
            assert!(matches!(result, Err(Error::TooLarge { limit: 8, .. })), "{result:?}");
            assert!(!out.exists());
            let (result, _) = run(&work, &[("ocx", EntryType::Regular, &[0; 8])], 8);
            result.unwrap();
        }

        #[test]
        fn decompressed_bytes_of_other_members_count_toward_the_total_cap() {
            let work = TempDir::new().unwrap();
            let padding = [0_u8; 4096];
            let members: [(&str, EntryType, &[u8]); 2] =
                [("pad", EntryType::Regular, &padding), ("ocx", EntryType::Regular, b"x")];
            let tight = Limits {
                member: 1024,
                total: 2048,
                entries: 100,
            };
            let (result, out) = run_limited(&work, &members, tight);
            assert!(matches!(result, Err(Error::TooLarge { limit: 2048, .. })), "{result:?}");
            assert!(!out.exists());
            let roomy = Limits {
                total: 1 << 20,
                ..tight
            };
            run_limited(&work, &members, roomy).0.unwrap();
        }

        #[test]
        fn more_entries_than_the_cap_are_refused() {
            let work = TempDir::new().unwrap();
            let files: Vec<String> = (0..6).map(|index| format!("file{index}")).collect();
            let mut members: Vec<(&str, EntryType, &[u8])> = files
                .iter()
                .map(|name| (name.as_str(), EntryType::Regular, &b"x"[..]))
                .collect();
            members.push(("ocx", EntryType::Regular, b"binary"));
            let few = Limits {
                entries: 5,
                ..limits(1024)
            };
            let (result, out) = run_limited(&work, &members, few);
            assert!(is_archive_error(&result), "{result:?}");
            assert!(result.unwrap_err().to_string().contains("more than 5 entries"));
            assert!(!out.exists());
            run_limited(&work, &members, Limits { entries: 7, ..few }).0.unwrap();
        }

        #[test]
        fn a_file_that_is_not_gzip_is_an_archive_error() {
            let work = TempDir::new().unwrap();
            let archive = work.path().join("a.tar.gz");
            std::fs::write(&archive, b"plain text, not gzip").unwrap();
            let result = extract_limited(&archive, ArchiveKind::TarGz, &work.path().join("out"), limits(1024));
            assert!(is_archive_error(&result), "{result:?}");
        }
    }

    mod zip_archive {
        use super::*;

        fn zip(work: &TempDir, entries: &[(&str, &[u8])]) -> PathBuf {
            zip_with_entries(entries, &work.path().join("a.zip"))
        }

        fn run(work: &TempDir, entries: &[(&str, &[u8])], limits: Limits) -> (Result<(), Error>, PathBuf) {
            let archive = zip(work, entries);
            let out = work.path().join("out");
            (extract_limited(&archive, ArchiveKind::Zip, &out, limits), out)
        }

        #[test]
        fn one_ocx_exe_is_written() {
            let work = TempDir::new().unwrap();
            let binary = work.path().join("src");
            std::fs::write(&binary, b"binary").unwrap();
            let archive = zip_with_binary(&binary, &work.path().join("a.zip"));
            let out = work.path().join("out");
            extract_limited(&archive, ArchiveKind::Zip, &out, limits(1024)).unwrap();
            assert_eq!(std::fs::read(out).unwrap(), b"binary");
        }

        #[test]
        fn a_duplicate_ocx_exe_is_an_archive_error_and_leaves_no_file() {
            let work = TempDir::new().unwrap();
            let (result, out) = run(&work, &[("ocx.exe", b"one"), ("ocx.exe", b"two")], limits(1024));
            assert!(is_archive_error(&result), "{result:?}");
            assert!(!out.exists());
        }

        #[test]
        fn no_ocx_exe_is_an_archive_error() {
            let work = TempDir::new().unwrap();
            let (result, out) = run(&work, &[("README", b"x"), ("ocx", b"x")], limits(1024));
            assert!(is_archive_error(&result), "{result:?}");
            assert!(!out.exists());
        }

        #[test]
        fn a_directory_entry_named_ocx_exe_is_ignored() {
            let work = TempDir::new().unwrap();
            let (result, _) = run(&work, &[("ocx.exe/", b"")], limits(1024));
            assert!(is_archive_error(&result), "{result:?}");
            let (result, out) = run(&work, &[("ocx.exe/", b""), ("ocx.exe", b"binary")], limits(1024));
            result.unwrap();
            assert_eq!(std::fs::read(out).unwrap(), b"binary");
        }

        #[test]
        fn a_member_over_the_cap_is_too_large_and_leaves_no_file() {
            let work = TempDir::new().unwrap();
            let (result, out) = run(&work, &[("ocx.exe", &[0; 9])], limits(8));
            assert!(matches!(result, Err(Error::TooLarge { limit: 8, .. })), "{result:?}");
            assert!(!out.exists());
            run(&work, &[("ocx.exe", &[0; 8])], limits(8)).0.unwrap();
        }

        #[test]
        fn traversal_and_nested_names_never_match() {
            let work = TempDir::new().unwrap();
            let names = ["../ocx.exe", "/ocx.exe", "bin/ocx.exe", "..\\ocx.exe"];
            let entries: Vec<(&str, &[u8])> = names.iter().map(|name| (*name, &b"x"[..])).collect();
            let (result, out) = run(&work, &entries, limits(1024));
            assert!(is_archive_error(&result), "{result:?}");
            assert!(!out.exists());
        }

        #[test]
        fn more_entries_than_the_cap_are_refused() {
            let work = TempDir::new().unwrap();
            let names: Vec<String> = (0..6).map(|index| format!("file{index}")).collect();
            let mut entries: Vec<(&str, &[u8])> = names.iter().map(|name| (name.as_str(), &b"x"[..])).collect();
            entries.push(("ocx.exe", b"binary"));
            let few = Limits {
                entries: 5,
                ..limits(1024)
            };
            let (result, _) = run(&work, &entries, few);
            assert!(is_archive_error(&result), "{result:?}");
            run(&work, &entries, Limits { entries: 7, ..few }).0.unwrap();
        }

        #[test]
        fn a_file_that_is_not_a_zip_is_an_archive_error() {
            let work = TempDir::new().unwrap();
            let archive = work.path().join("a.zip");
            std::fs::write(&archive, b"plain text, not a zip").unwrap();
            let result = extract_limited(&archive, ArchiveKind::Zip, &work.path().join("out"), limits(1024));
            assert!(is_archive_error(&result), "{result:?}");
        }
    }
}
