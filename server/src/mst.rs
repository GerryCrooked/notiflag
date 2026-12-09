//! Windows Installer transform (.mst) that sets properties of the client MSI. Group Policy and some
//! deployment tools cannot pass parameters to an MSI, but they accept a transform.
//!
//! A transform is an OLE compound file like the MSI itself. This one only adds rows to the table
//! `Property`; it has no validation flags, so the same file fits every version of the installer.
use std::io::{Cursor, Write};

/// Class ID that marks the compound file as a transform.
const TRANSFORM_CLSID: uuid::Uuid = uuid::Uuid::from_u128(0x000c1082_0000_0000_c000_000000000046);

/// Windows Installer packs two characters of a table name into one UTF-16 unit.
fn table_stream(name: &str) -> String {
    const CHARS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz._";
    let code = |b: u8| CHARS.iter().position(|c| *c == b).expect("table name") as u32;
    let mut out = String::from('\u{4840}');
    for pair in name.as_bytes().chunks(2) {
        let unit = match pair {
            [a, b] => 0x3800 + code(*a) + (code(*b) << 6),
            _ => 0x4800 + code(pair[0]),
        };
        out.push(char::from_u32(unit).expect("not a surrogate"));
    }
    out
}

/// The property set "SummaryInformation" with the fields a transform needs.
fn summary() -> Vec<u8> {
    enum V {
        I2(i16),
        I4(i32),
        Str(&'static str),
    }
    const NONE: &str = "{00000000-0000-0000-0000-000000000000}0.0.0;{00000000-0000-0000-0000-000000000000}0.0.0";
    let fields = [
        (1u32, V::I2(1252)),      // code page
        (2, V::Str("Transform")), // title
        (7, V::Str("x64;1033")),  // platform and language
        (8, V::Str("x64;1033")),
        (9, V::Str(NONE)), // product codes, not checked
        (14, V::I4(500)),  // Windows Installer 5
        (16, V::I4(0)),    // no validation, no suppressed errors
    ];
    let mut index = Vec::new();
    let mut values = Vec::new();
    let start = 8 + fields.len() as u32 * 8;
    for (id, value) in &fields {
        index.extend(id.to_le_bytes());
        index.extend((start + values.len() as u32).to_le_bytes());
        match value {
            V::I2(n) => {
                values.extend(2u32.to_le_bytes());
                values.extend(n.to_le_bytes());
            }
            V::I4(n) => {
                values.extend(3u32.to_le_bytes());
                values.extend(n.to_le_bytes());
            }
            V::Str(s) => {
                values.extend(30u32.to_le_bytes());
                values.extend((s.len() as u32 + 1).to_le_bytes());
                values.extend(s.as_bytes());
                values.push(0);
            }
        }
        values.resize(values.len().next_multiple_of(4), 0);
    }
    let mut out = vec![0xFE, 0xFF, 0, 0, 5, 0, 2, 0]; // byte order, format, OS version (Windows)
    out.extend([0; 16]);
    out.extend(1u32.to_le_bytes()); // one section: FMTID_SummaryInformation at offset 48
    out.extend(uuid::uuid!("f29f85e0-4ff9-1068-ab91-08002b27b3d9").to_bytes_le());
    out.extend(48u32.to_le_bytes());
    out.extend((start + values.len() as u32).to_le_bytes());
    out.extend((fields.len() as u32).to_le_bytes());
    out.extend(index);
    out.extend(values);
    out
}

/// A transform that adds these properties. Names and values must be short ASCII texts.
pub fn properties(rows: &[(&str, &str)]) -> std::io::Result<Vec<u8>> {
    // String pool: code page (0 = neutral), then length and reference count of each string, numbered from 1.
    let mut pool = 0u32.to_le_bytes().to_vec();
    let mut strings = Vec::new();
    let mut table = Vec::new();
    let mut next = 1u16;
    for (name, value) in rows {
        table.extend(0x0201u16.to_le_bytes()); // new row, two columns follow
        for text in [name, value] {
            pool.extend((text.len() as u16).to_le_bytes());
            pool.extend(1u16.to_le_bytes());
            strings.extend(text.as_bytes());
            table.extend(next.to_le_bytes());
            next += 1;
        }
    }
    let mut file = cfb::CompoundFile::create_with_version(cfb::Version::V3, Cursor::new(Vec::new()))?;
    file.set_storage_clsid("/", TRANSFORM_CLSID)?;
    for (name, data) in [
        ("\u{5}SummaryInformation".to_string(), summary()),
        (table_stream("_StringPool"), pool),
        (table_stream("_StringData"), strings),
        (table_stream("Property"), table),
    ] {
        file.create_stream(format!("/{name}"))?.write_all(&data)?;
    }
    file.flush()?;
    Ok(file.into_inner().into_inner())
}

/// The `ProductVersion` of an installer, read from its table `Property`. None if the file is not an
/// installer or the value cannot be read with certainty (then the caller simply has no version).
pub fn product_version(msi: &[u8]) -> Option<String> {
    use std::io::Read;
    let mut file = cfb::CompoundFile::open(Cursor::new(msi)).ok()?;
    let mut read = |name: &str| -> Option<Vec<u8>> {
        let mut data = Vec::new();
        file.open_stream(format!("/{}", table_stream(name))).ok()?.read_to_end(&mut data).ok()?;
        Some(data)
    };
    let (pool, data, table) = (read("_StringPool")?, read("_StringData")?, read("Property")?);
    let word = |b: &[u8], at: usize| u16::from_le_bytes([b[at], b[at + 1]]) as usize;
    if pool.len() < 4 || !pool.len().is_multiple_of(4) {
        return None;
    }
    // The high bit of the code page marks string ids of three bytes instead of two.
    let width = if pool[3] & 0x80 != 0 { 3 } else { 2 };
    // Strings are numbered from 1 in pool order; their texts follow each other in _StringData.
    let mut strings: Vec<&[u8]> = vec![&[]];
    let mut offset = 0;
    for entry in pool[4..].chunks(4) {
        let (len, refs) = (word(entry, 0), word(entry, 2));
        if len == 0 && refs != 0 {
            return None; // a string over 64 KiB, stored differently; never in our installer
        }
        strings.push(data.get(offset..offset + len)?);
        offset += len;
    }
    // Columns one after the other: all names (Property), then all values (Value).
    if table.is_empty() || !table.len().is_multiple_of(2 * width) {
        return None;
    }
    let rows = table.len() / (2 * width);
    let id = |at: usize| {
        let low = word(&table, at);
        if width == 3 {
            low | (table[at + 2] as usize) << 16
        } else {
            low
        }
    };
    let row = (0..rows).find(|r| strings.get(id(r * width)) == Some(&&b"ProductVersion"[..]))?;
    let version = std::str::from_utf8(strings.get(id((rows + row) * width))?).ok()?;
    let plain = !version.is_empty() && version.len() <= 20 && version.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    plain.then(|| version.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn transform_adds_the_properties() {
        let mst = properties(&[("SERVERURL", "https://status.example.com"), ("CLIENTTOKEN", "abc123")]).unwrap();
        let mut file = cfb::CompoundFile::open(Cursor::new(mst)).unwrap();
        assert_eq!(*file.root_entry().clsid(), TRANSFORM_CLSID);
        let mut read = |name: &str| {
            let mut data = Vec::new();
            file.open_stream(format!("/{}", table_stream(name))).unwrap().read_to_end(&mut data).unwrap();
            data
        };
        assert_eq!(read("_StringData"), b"SERVERURLhttps://status.example.comCLIENTTOKENabc123");
        assert_eq!(read("_StringPool"), [0, 0, 0, 0, 9, 0, 1, 0, 26, 0, 1, 0, 11, 0, 1, 0, 6, 0, 1, 0]);
        assert_eq!(read("Property"), [1, 2, 1, 0, 2, 0, 1, 2, 3, 0, 4, 0]);
    }

    /// A minimal installer database: string pool, string data and the table Property, column by column.
    fn installer(rows: &[(&str, &str)], empty_slot: bool) -> Vec<u8> {
        let mut pool = 1252u32.to_le_bytes().to_vec();
        let mut strings = Vec::new();
        let mut ids = Vec::new();
        let mut next = 1u16;
        if empty_slot {
            pool.extend([0, 0, 0, 0]); // an unused id, as the Windows Installer leaves them
            next += 1;
        }
        for (name, value) in rows {
            for text in [name, value] {
                pool.extend((text.len() as u16).to_le_bytes());
                pool.extend(1u16.to_le_bytes());
                strings.extend(text.as_bytes());
                ids.push(next);
                next += 1;
            }
        }
        let mut table = Vec::new();
        for column in 0..2 {
            for row in 0..rows.len() {
                table.extend(ids[row * 2 + column].to_le_bytes());
            }
        }
        let mut file = cfb::CompoundFile::create_with_version(cfb::Version::V3, Cursor::new(Vec::new())).unwrap();
        for (name, data) in [
            (table_stream("_StringPool"), pool),
            (table_stream("_StringData"), strings),
            (table_stream("Property"), table),
        ] {
            file.create_stream(format!("/{name}")).unwrap().write_all(&data).unwrap();
        }
        file.flush().unwrap();
        file.into_inner().into_inner()
    }

    #[test]
    fn product_version_from_the_installer() {
        let rows = [("Manufacturer", "Notiflag"), ("ProductVersion", "0.8.152"), ("UpgradeCode", "{F2AB}")];
        assert_eq!(product_version(&installer(&rows, false)).as_deref(), Some("0.8.152"));
        assert_eq!(product_version(&installer(&rows, true)).as_deref(), Some("0.8.152"));
        assert_eq!(product_version(&installer(&[("ProductVersion", "1.0<script>")], false)), None);
        assert_eq!(product_version(&installer(&[("Manufacturer", "Notiflag")], false)), None);
        assert_eq!(product_version(b"not an installer"), None);
        // A transform has no ProductVersion either.
        assert_eq!(product_version(&properties(&[("SERVERURL", "https://x.example")]).unwrap()), None);
    }
}
