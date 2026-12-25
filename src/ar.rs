//! `ar` static-archive format model and parser.

use serde::Serialize;

/// Archive magic variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ArchiveKind {
    /// Standard `!<arch>\n` archive (member contents inline).
    Standard,
    /// Thin archive `!<thin>\n` (members are path references).
    Thin,
    /// BSD-style archive `!<arch>\n` with `#1/` extended names — parsed as Standard.
    Bsd,
}

/// One member of an archive.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Member {
    /// Resolved member name (long-name table / `#1/` names resolved).
    pub name: String,
    /// Modification time (raw decimal string as stored).
    pub mtime: String,
    /// Owner uid.
    pub uid: String,
    /// Owner gid.
    pub gid: String,
    /// File mode (octal string).
    pub mode: String,
    /// Declared size in bytes.
    pub size: u64,
    /// Offset of member data within the archive file.
    pub data_offset: u64,
    /// Whether this member is the special long-name table (`//`) or
    /// symbol table (`/` or `/SYM64/`).
    pub is_special: bool,
    /// For thin archives: the referenced path.
    pub thin_path: Option<String>,
}

/// A parsed archive.
#[derive(Debug)]
pub struct Archive {
    /// Archive flavor detected from the magic.
    pub kind: ArchiveKind,
    /// All members in file order (including special members).
    pub members: Vec<Member>,
}

impl Archive {
    /// Empty archive placeholder (used when creating a new archive file).
    pub fn empty() -> Self {
        Self {
            kind: ArchiveKind::Standard,
            members: Vec::new(),
        }
    }

    /// Non-special members only.
    pub fn files(&self) -> impl Iterator<Item = &Member> {
        self.members.iter().filter(|m| !m.is_special)
    }

    /// Look up a member by name.
    pub fn find(&self, name: &str) -> Option<&Member> {
        self.members
            .iter()
            .find(|m| !m.is_special && m.name == name)
    }

    /// Member names.
    pub fn names(&self) -> Vec<String> {
        self.files().map(|m| m.name.clone()).collect()
    }
}

/// Errors while parsing archives.
#[derive(Debug, thiserror::Error)]
pub enum ArError {
    /// Input is too short or has a bad magic.
    #[error("not an ar archive")]
    BadMagic,
    /// Truncated or malformed member header.
    #[error("malformed member header at offset {0}")]
    BadHeader(u64),
    /// Member size is not a valid decimal number.
    #[error("bad member size at offset {0}")]
    BadSize(u64),
    /// Declared member data runs past end of input.
    #[error("member '{name}' truncated (need {size} bytes at {offset})")]
    Truncated {
        /// Member name.
        name: String,
        /// Declared size.
        size: u64,
        /// Data offset.
        offset: u64,
    },
    /// Long-name table references an out-of-range offset.
    #[error("long name offset {0} out of range")]
    BadLongName(u64),
}

pub(crate) const STD_MAGIC: &[u8] = b"!<arch>\n";
const THIN_MAGIC: &[u8] = b"!<thin>\n";
const HEADER_LEN: usize = 60;

/// Parse an archive from bytes.
pub fn parse(data: &[u8]) -> Result<Archive, ArError> {
    let (kind, mut pos) = if data.starts_with(STD_MAGIC) {
        (ArchiveKind::Standard, STD_MAGIC.len())
    } else if data.starts_with(THIN_MAGIC) {
        (ArchiveKind::Thin, THIN_MAGIC.len())
    } else {
        return Err(ArError::BadMagic);
    };

    let mut members = Vec::new();
    let mut long_names: Option<Vec<u8>> = None;

    while pos + HEADER_LEN <= data.len() {
        let hdr = &data[pos..pos + HEADER_LEN];
        if hdr == [b'\n'; HEADER_LEN] {
            // Some archives pad with a newline between members — skip.
            pos += 1;
            continue;
        }
        if &hdr[58..60] != b"`\n" {
            return Err(ArError::BadHeader(pos as u64));
        }
        let raw_name = std::str::from_utf8(&hdr[0..16])
            .map_err(|_| ArError::BadHeader(pos as u64))?
            .trim_end()
            .to_string();
        let size_str = std::str::from_utf8(&hdr[48..58])
            .map_err(|_| ArError::BadHeader(pos as u64))?
            .trim()
            .to_string();
        let size: u64 = size_str.parse().map_err(|_| ArError::BadSize(pos as u64))?;
        let data_start = pos + HEADER_LEN;
        let data_end = data_start
            .checked_add(size as usize)
            .ok_or(ArError::BadSize(pos as u64))?;
        if data_end > data.len() {
            return Err(ArError::Truncated {
                name: raw_name.clone(),
                size,
                offset: data_start as u64,
            });
        }
        let member_data = &data[data_start..data_end];

        let (name, is_special) = resolve_name(&raw_name, member_data, &long_names, kind)?;
        let thin_path = if kind == ArchiveKind::Thin && !is_special {
            Some(name.clone())
        } else {
            None
        };

        let member = Member {
            name,
            mtime: field(hdr, 16, 12),
            uid: field(hdr, 28, 6),
            gid: field(hdr, 34, 6),
            mode: field(hdr, 40, 8),
            size,
            data_offset: data_start as u64,
            is_special,
            thin_path,
        };
        if raw_name == "//" {
            long_names = Some(member_data.to_vec());
        }
        members.push(member);

        // Members are 2-byte aligned.
        pos = data_end + (data_end & 1);
    }

    Ok(Archive { kind, members })
}

fn field(hdr: &[u8], off: usize, len: usize) -> String {
    std::str::from_utf8(&hdr[off..off + len])
        .unwrap_or("")
        .trim()
        .to_string()
}

/// Resolve a raw header name to a real member name.
fn resolve_name(
    raw: &str,
    data: &[u8],
    long_names: &Option<Vec<u8>>,
    kind: ArchiveKind,
) -> Result<(String, bool), ArError> {
    // Special members.
    if raw == "/" || raw == "/SYM64/" {
        return Ok((raw.to_string(), true));
    }
    if raw == "//" {
        return Ok(("//".to_string(), true));
    }
    // Long-name table reference: "/<offset>"
    if let Some(off_str) = raw.strip_prefix('/') {
        if let Ok(off) = off_str.trim().parse::<usize>() {
            let table = long_names
                .as_ref()
                .ok_or(ArError::BadLongName(off as u64))?;
            let end = table[off..]
                .iter()
                .position(|&b| b == 0)
                .map(|i| off + i)
                .unwrap_or(table.len());
            let name = std::str::from_utf8(&table[off..end])
                .map_err(|_| ArError::BadLongName(off as u64))?
                .to_string();
            return Ok((name, false));
        }
    }
    // BSD #1/<len> extended name: first <len> bytes of data are the name.
    if let Some(rest) = raw.strip_prefix("#1/") {
        if let Ok(n) = rest.trim().parse::<usize>() {
            if n <= data.len() {
                let name = String::from_utf8_lossy(&data[..n]).to_string();
                return Ok((name, false));
            }
        }
    }
    // Names ending in "/" are truncated short names (GNU style) — strip it.
    let name = if kind == ArchiveKind::Thin {
        raw.to_string()
    } else {
        raw.trim_end_matches('/').to_string()
    };
    Ok((name, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a minimal archive with the given members.
    fn build(members: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = STD_MAGIC.to_vec();
        for (name, data) in members {
            let mut hdr = [b' '; HEADER_LEN];
            let n = name.as_bytes();
            let nlen = n.len().min(16);
            hdr[..nlen].copy_from_slice(&n[..nlen]);
            if nlen == 16 {
                hdr[15] = b'/';
            }
            hdr[16..28].copy_from_slice(b"0           ");
            hdr[28..34].copy_from_slice(b"0     ");
            hdr[34..40].copy_from_slice(b"0     ");
            hdr[40..48].copy_from_slice(b"100644  ");
            let size = format!("{:<10}", data.len());
            hdr[48..58].copy_from_slice(size.as_bytes());
            hdr[58..60].copy_from_slice(b"`\n");
            out.extend_from_slice(&hdr);
            out.extend_from_slice(data);
            if data.len() & 1 == 1 {
                out.push(b'\n');
            }
        }
        out
    }

    #[test]
    fn parses_members() {
        let a = build(&[("foo.o", b"AAAA"), ("bar.o", b"BB")]);
        let arc = parse(&a).unwrap();
        assert_eq!(arc.kind, ArchiveKind::Standard);
        assert_eq!(arc.names(), vec!["foo.o", "bar.o"]);
        assert_eq!(arc.find("foo.o").unwrap().size, 4);
        assert_eq!(arc.find("bar.o").unwrap().size, 2);
    }

    #[test]
    fn thin_archive() {
        let mut a = THIN_MAGIC.to_vec();
        let mut hdr = [b' '; HEADER_LEN];
        hdr[..9].copy_from_slice(b"/path/x.o");
        hdr[16..28].copy_from_slice(b"0           ");
        hdr[28..34].copy_from_slice(b"0     ");
        hdr[34..40].copy_from_slice(b"0     ");
        hdr[40..48].copy_from_slice(b"100644  ");
        hdr[48..58].copy_from_slice(b"10        ");
        hdr[58..60].copy_from_slice(b"`\n");
        a.extend_from_slice(&hdr);
        a.extend_from_slice(b"/real/path");
        let arc = parse(&a).unwrap();
        assert_eq!(arc.kind, ArchiveKind::Thin);
        let m = arc.find("/path/x.o").unwrap();
        assert_eq!(m.thin_path.as_deref(), Some("/path/x.o"));
    }

    #[test]
    fn rejects_bad_magic_and_truncation() {
        assert!(matches!(parse(b"not an archive"), Err(ArError::BadMagic)));
        let mut a = build(&[("x.o", b"12345")]);
        a.truncate(a.len() - 2); // cut member data
        assert!(matches!(parse(&a), Err(ArError::Truncated { .. })));
    }

    #[test]
    fn long_name_table() {
        // // member containing "verylongname.o\0"
        let table = b"verylongname.o\0";
        let mut a = STD_MAGIC.to_vec();
        let mut hdr = [b' '; HEADER_LEN];
        hdr[..2].copy_from_slice(b"//");
        hdr[16..28].copy_from_slice(b"0           ");
        hdr[28..34].copy_from_slice(b"0     ");
        hdr[34..40].copy_from_slice(b"0     ");
        hdr[40..48].copy_from_slice(b"100644  ");
        hdr[48..58].copy_from_slice(format!("{:<10}", table.len()).as_bytes());
        hdr[58..60].copy_from_slice(b"`\n");
        a.extend_from_slice(&hdr);
        a.extend_from_slice(table);
        if table.len() & 1 == 1 {
            a.push(b'\n');
        }
        // member referencing offset 0
        let mut hdr2 = [b' '; HEADER_LEN];
        hdr2[..2].copy_from_slice(b"/0");
        hdr2[16..28].copy_from_slice(b"0           ");
        hdr2[28..34].copy_from_slice(b"0     ");
        hdr2[34..40].copy_from_slice(b"0     ");
        hdr2[40..48].copy_from_slice(b"100644  ");
        hdr2[48..58].copy_from_slice(b"4         ");
        hdr2[58..60].copy_from_slice(b"`\n");
        a.extend_from_slice(&hdr2);
        a.extend_from_slice(b"DATA");
        let arc = parse(&a).unwrap();
        assert_eq!(arc.names(), vec!["verylongname.o"]);
    }
}
