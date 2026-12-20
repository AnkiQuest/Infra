//! Reads ZIP archives whose entries are stored, as AnkiQuest-Art's releases
//! are. The caller has checked the archive's SHA-256 against the pin.

const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
const LOCAL: u32 = 0x0403_4b50;

/// Compression method: stored.
const STORED: u16 = 0;

/// Header lengths before their variable part.
const END_LEN: usize = 22;
const CENTRAL_LEN: usize = 46;
const LOCAL_LEN: usize = 30;

/// The file type bits of a Unix mode, and those of a symlink.
const TYPE: u32 = 0o170_000;
const LINK: u32 = 0o120_000;

/// The archive's files, as (name, contents). Folders are left out.
pub fn entries(bytes: &[u8]) -> Result<Vec<(String, &[u8])>, String> {
    let last = bytes
        .len()
        .checked_sub(END_LEN)
        .ok_or("not a ZIP archive")?;
    let end = (last.saturating_sub(usize::from(u16::MAX))..=last)
        .rev()
        .find(|&at| u32_at(bytes, at) == Ok(END))
        .ok_or("not a ZIP archive")?;
    let count = u16_at(bytes, end + 10)?;
    let mut at = u32_at(bytes, end + 16)? as usize;
    let mut out = Vec::new();
    for _ in 0..count {
        if u32_at(bytes, at)? != CENTRAL {
            return Err("broken central directory".to_owned());
        }
        let length = |offset| u16_at(bytes, at + offset).map(usize::from);
        let name = slice(bytes, at + CENTRAL_LEN, length(28)?)?;
        let name = String::from_utf8(name.to_vec()).map_err(|_| "a name is not UTF-8")?;
        let size = u32_at(bytes, at + 24)? as usize;
        let local = u32_at(bytes, at + 42)? as usize;
        if u16_at(bytes, at + 10)? != STORED || u32_at(bytes, at + 20)? as usize != size {
            return Err(format!("{name}: expected a stored entry"));
        }
        if (u32_at(bytes, at + 38)? >> 16) & TYPE == LINK {
            return Err(format!("{name}: refusing a link"));
        }
        at += CENTRAL_LEN + length(28)? + length(30)? + length(32)?;
        if name.ends_with('/') {
            continue;
        }

        // The data follows the local header.
        if u32_at(bytes, local)? != LOCAL {
            return Err(format!("{name}: broken local header"));
        }
        let name_len = usize::from(u16_at(bytes, local + 26)?);
        let extra_len = usize::from(u16_at(bytes, local + 28)?);
        let start = local + LOCAL_LEN + name_len + extra_len;
        out.push((name, slice(bytes, start, size)?));
    }
    Ok(out)
}

fn slice(bytes: &[u8], at: usize, len: usize) -> Result<&[u8], String> {
    at.checked_add(len)
        .and_then(|end| bytes.get(at..end))
        .ok_or_else(|| "truncated ZIP archive".to_owned())
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16, String> {
    let b = slice(bytes, at, 2)?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, String> {
    let b = slice(bytes, at, 4)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// A stored archive of (name, Unix mode, contents).
#[cfg(test)]
pub fn stored(files: &[(&str, u32, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, mode, bytes) in files {
        let offset = (out.len() as u32).to_le_bytes();
        let size = (bytes.len() as u32).to_le_bytes();
        let length = (name.len() as u16).to_le_bytes();
        let sizes = [&size[..], &size, &length].concat();
        out.extend([&LOCAL.to_le_bytes()[..], &[0; 14], &sizes, &[0; 2]].concat());
        out.extend([name.as_bytes(), bytes].concat());
        central.extend([&CENTRAL.to_le_bytes()[..], &[0; 16], &sizes, &[0; 8]].concat());
        central.extend([&(mode << 16).to_le_bytes()[..], &offset].concat());
        central.extend(name.as_bytes());
    }
    let start = (out.len() as u32).to_le_bytes();
    let size = (central.len() as u32).to_le_bytes();
    let count = (files.len() as u16).to_le_bytes();
    out.extend(central);
    out.extend([&END.to_le_bytes()[..], &[0; 4], &count, &count].concat());
    out.extend([&size[..], &start, &[0; 2]].concat());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_read_and_folders_left_out() {
        let zip = stored(&[("a/", 0o040_755, b""), ("a/b.png", 0o100_644, b"png")]);
        let found = entries(&zip).unwrap();
        assert_eq!(found, [("a/b.png".to_owned(), &b"png"[..])]);
    }

    #[test]
    fn links_compressed_entries_and_broken_archives_are_refused() {
        let link = stored(&[("a", 0o120_777, b"/etc")]);
        assert!(entries(&link).unwrap_err().contains("link"));
        let zip = stored(&[("a", 0o100_644, b"bytes")]);
        let central = zip.len() - END_LEN - CENTRAL_LEN - 1;
        let mut deflated = zip.clone();
        deflated[central + 10] = 8;
        assert!(entries(&deflated).unwrap_err().contains("stored"));
        assert!(entries(b"PK").is_err());
        let mut far = zip.clone();
        far[central + 42] = 0xff;
        assert!(entries(&far).unwrap_err().contains("truncated"));
    }
}
