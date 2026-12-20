//! Minimal ZIP writer and reader (stored, no compression). Enough to bundle the already
//! compressed installer with a few small text files, and to read back the backups this server
//! wrote, without a dependency.

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *slot = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc = table[((crc ^ byte as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

fn u16le(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn u32le(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// Builds an archive from (name, content) pairs. Names must be plain ASCII file names.
pub fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    const DATE: u16 = ((2026 - 1980) << 9) | (1 << 5) | 1; // 2026-01-01, fixed for reproducible output
    let mut out = Vec::new();
    let mut directory = Vec::new();
    for (name, data) in files {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        // Local header and central directory entry share these fields.
        let mut common = Vec::new();
        u16le(&mut common, 20); // version needed
        u16le(&mut common, 0); // flags
        u16le(&mut common, 0); // method: stored
        u16le(&mut common, 0); // time
        u16le(&mut common, DATE);
        u32le(&mut common, crc);
        u32le(&mut common, size);
        u32le(&mut common, size);
        u16le(&mut common, name.len() as u16);
        u16le(&mut common, 0); // extra length

        u32le(&mut out, 0x0403_4b50);
        out.extend_from_slice(&common);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        u32le(&mut directory, 0x0201_4b50);
        u16le(&mut directory, 20); // version made by
        directory.extend_from_slice(&common);
        u16le(&mut directory, 0); // comment length
        u16le(&mut directory, 0); // disk number
        u16le(&mut directory, 0); // internal attributes
        u32le(&mut directory, 0); // external attributes
        u32le(&mut directory, offset);
        directory.extend_from_slice(name.as_bytes());
    }
    let directory_offset = out.len() as u32;
    out.extend_from_slice(&directory);
    u32le(&mut out, 0x0605_4b50);
    u16le(&mut out, 0);
    u16le(&mut out, 0);
    u16le(&mut out, files.len() as u16);
    u16le(&mut out, files.len() as u16);
    u32le(&mut out, directory.len() as u32);
    u32le(&mut out, directory_offset);
    u16le(&mut out, 0);
    out
}

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?))
}
fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

/// Reads an archive of stored (uncompressed) files, as `archive` writes them: (name, content)
/// in their order. `None` for anything else: another format, compressed or damaged entries.
pub fn read(data: &[u8]) -> Option<Vec<(String, &[u8])>> {
    // The end record is the last 22 bytes, unless a comment follows it.
    let search = data.len().saturating_sub(22 + 0xFFFF);
    let end = (search..=data.len().checked_sub(22)?).rev().find(|&i| u32_at(data, i) == Some(0x0605_4b50))?;
    let count = u16_at(data, end + 10)? as usize;
    let mut at = u32_at(data, end + 16)? as usize;
    let mut files = Vec::with_capacity(count);
    for _ in 0..count {
        if u32_at(data, at)? != 0x0201_4b50 || u16_at(data, at + 10)? != 0 || u16_at(data, at + 8)? & 1 != 0 {
            return None; // not a directory entry, compressed or encrypted
        }
        let crc = u32_at(data, at + 16)?;
        let size = u32_at(data, at + 20)? as usize;
        let name_len = u16_at(data, at + 28)? as usize;
        let skip = name_len + u16_at(data, at + 30)? as usize + u16_at(data, at + 32)? as usize;
        let local = u32_at(data, at + 42)? as usize;
        let name = std::str::from_utf8(data.get(at + 46..at + 46 + name_len)?).ok()?.to_string();
        if u32_at(data, local)? != 0x0403_4b50 {
            return None;
        }
        let start = local + 30 + u16_at(data, local + 26)? as usize + u16_at(data, local + 28)? as usize;
        let content = data.get(start..start.checked_add(size)?)?;
        if crc32(content) != crc {
            return None;
        }
        files.push((name, content));
        at += 46 + skip;
    }
    Some(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crc_reference_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }
    #[test]
    fn archive_layout() {
        let zip = archive(&[("a.txt", b"hello"), ("b.cmd", b"")]);
        assert_eq!(&zip[..4], &[0x50, 0x4b, 0x03, 0x04]);
        assert_eq!(&zip[zip.len() - 22..zip.len() - 18], &[0x50, 0x4b, 0x05, 0x06]);
        assert_eq!(zip[zip.len() - 12], 2); // entry count
    }
    #[test]
    fn read_back() {
        let zip = archive(&[("manifest.json", b"{}"), ("notiflag.sqlite", b"data"), ("empty", b"")]);
        let files = read(&zip).unwrap();
        let names: Vec<_> = files.iter().map(|(n, c)| (n.as_str(), *c)).collect();
        assert_eq!(names, [("manifest.json", &b"{}"[..]), ("notiflag.sqlite", b"data"), ("empty", b"")]);
        // A changed byte breaks the checksum; something else is no archive.
        let mut broken = zip.clone();
        broken[30 + "manifest.json".len()] = b'[';
        assert!(read(&broken).is_none());
        assert!(read(b"NOTIFLAG").is_none());
        assert!(read(&zip[..zip.len() - 5]).is_none());
    }
}
