//! High-level archive operations: create, list, extract, delete.

use crate::ar::{parse, ArError, Archive, ArchiveKind, STD_MAGIC};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

const HEADER_LEN: usize = 60;

/// A member to write into an archive.
#[derive(Debug, Clone)]
pub struct NewMember {
    /// Member name (will use long-name table when >16 chars).
    pub name: String,
    /// Member contents.
    pub data: Vec<u8>,
    /// Mode string (octal), default `100644`.
    pub mode: Option<String>,
}

/// Build archive bytes from members (standard `!<arch>` format,
/// GNU long-name table for names >15 chars).
pub fn build(members: &[NewMember]) -> Vec<u8> {
    // Decide which names need the long-name table.
    let mut long_table: Vec<u8> = Vec::new();
    let mut long_offsets: Vec<Option<usize>> = Vec::new();
    for m in members {
        if m.name.len() > 15 || m.name.contains('/') {
            long_offsets.push(Some(long_table.len()));
            long_table.extend_from_slice(m.name.as_bytes());
            long_table.push(0);
            // pad to even
            if long_table.len() & 1 == 1 {
                long_table.push(b'\n');
            }
        } else {
            long_offsets.push(None);
        }
    }

    let mut out = STD_MAGIC.to_vec();

    // Emit // long-name table first if needed.
    if !long_table.is_empty() {
        write_header(&mut out, "//", long_table.len() as u64, "100644");
        out.extend_from_slice(&long_table);
        if long_table.len() & 1 == 1 {
            out.push(b'\n');
        }
    }

    for (i, m) in members.iter().enumerate() {
        let mode = m.mode.clone().unwrap_or_else(|| "100644".into());
        match long_offsets[i] {
            Some(off) => {
                write_header(&mut out, &format!("/{off}"), m.data.len() as u64, &mode);
            }
            None => {
                let mut n = m.name.clone();
                if n.len() < 16 {
                    n.push('/');
                }
                write_header(&mut out, &n, m.data.len() as u64, &mode);
            }
        }
        out.extend_from_slice(&m.data);
        if m.data.len() & 1 == 1 {
            out.push(b'\n');
        }
    }
    out
}

fn write_header(out: &mut Vec<u8>, name: &str, size: u64, mode: &str) {
    let mut hdr = [b' '; HEADER_LEN];
    let nb = name.as_bytes();
    let nlen = nb.len().min(16);
    hdr[..nlen].copy_from_slice(&nb[..nlen]);
    hdr[16..28].copy_from_slice(b"0           ");
    hdr[28..34].copy_from_slice(b"0     ");
    hdr[34..40].copy_from_slice(b"0     ");
    let mode_b = mode.as_bytes();
    let mlen = mode_b.len().min(8);
    hdr[40..40 + mlen].copy_from_slice(&mode_b[..mlen]);
    let size_s = format!("{size:<10}");
    hdr[48..58].copy_from_slice(size_s.as_bytes());
    hdr[58..60].copy_from_slice(b"`\n");
    out.extend_from_slice(&hdr);
}

/// Errors for archive operations.
#[derive(Debug, thiserror::Error)]
pub enum OpError {
    /// Underlying I/O failure.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// Parse failure.
    #[error("{0}")]
    Parse(#[from] ArError),
    /// Member not found.
    #[error("member '{0}' not found in archive")]
    NotFound(String),
}

/// Read and parse an archive file.
pub fn read_archive(path: &Path) -> Result<(Vec<u8>, Archive), OpError> {
    let data = fs::read(path)?;
    let arc = parse(&data)?;
    Ok((data, arc))
}

/// Extract member bytes (standard archives only).
pub fn extract_member(data: &[u8], arc: &Archive, name: &str) -> Result<Vec<u8>, OpError> {
    let m = arc
        .find(name)
        .ok_or_else(|| OpError::NotFound(name.into()))?;
    if arc.kind == ArchiveKind::Thin {
        // Thin member data is the path string, not content.
        return Ok(m.name.as_bytes().to_vec());
    }
    let start = m.data_offset as usize;
    let end = start + m.size as usize;
    if end > data.len() {
        return Err(ArError::Truncated {
            name: name.into(),
            size: m.size,
            offset: m.data_offset,
        }
        .into());
    }
    Ok(data[start..end].to_vec())
}

/// Delete members by name, returning a rebuilt archive.
/// Special members (symbol/long-name tables) are preserved only if still
/// referenced; for simplicity we rebuild without symbol tables and recompute
/// the long-name table.
pub fn delete_members(path: &Path, names: &HashSet<String>) -> Result<usize, OpError> {
    let (data, arc) = read_archive(path)?;
    let mut kept: Vec<NewMember> = Vec::new();
    let mut removed = 0usize;
    for m in arc.files() {
        if names.contains(&m.name) {
            removed += 1;
            continue;
        }
        let content = extract_member(&data, &arc, &m.name)?;
        kept.push(NewMember {
            name: m.name.clone(),
            data: content,
            mode: Some(m.mode.clone()),
        });
    }
    if removed == 0 {
        return Ok(0);
    }
    let bytes = build(&kept);
    // Atomic write via temp file.
    let tmp = path.with_extension("ar.tmp");
    fs::write(&tmp, &bytes)?;
    fs::rename(&tmp, path)?;
    Ok(removed)
}

/// Replace/add members in an archive (like `ar r`). Existing members with
/// the same name are replaced; others preserved.
pub fn replace_members(path: &Path, members: &[NewMember]) -> Result<usize, OpError> {
    let (data, arc) = if path.exists() {
        read_archive(path)?
    } else {
        (Vec::new(), Archive::empty())
    };
    let mut order: Vec<String> = Vec::new();
    let mut map: std::collections::HashMap<String, NewMember> = std::collections::HashMap::new();
    for m in arc.files() {
        let content = extract_member(&data, &arc, &m.name)?;
        order.push(m.name.clone());
        map.insert(
            m.name.clone(),
            NewMember {
                name: m.name.clone(),
                data: content,
                mode: Some(m.mode.clone()),
            },
        );
    }
    let mut added = 0usize;
    for nm in members {
        if map.contains_key(&nm.name) {
            map.insert(nm.name.clone(), nm.clone());
        } else {
            order.push(nm.name.clone());
            map.insert(nm.name.clone(), nm.clone());
            added += 1;
        }
    }
    let rebuilt: Vec<NewMember> = order.iter().filter_map(|n| map.get(n).cloned()).collect();
    let bytes = build(&rebuilt);
    let tmp = path.with_extension("ar.tmp");
    fs::write(&tmp, &bytes)?;
    fs::rename(&tmp, path)?;
    Ok(added)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_build_parse() {
        let members = vec![
            NewMember {
                name: "a.o".into(),
                data: b"AAAA".to_vec(),
                mode: None,
            },
            NewMember {
                name: "very-long-member-name.o".into(),
                data: b"BB".to_vec(),
                mode: None,
            },
        ];
        let bytes = build(&members);
        let arc = parse(&bytes).unwrap();
        assert_eq!(arc.names(), vec!["a.o", "very-long-member-name.o"]);
        let m = arc.find("very-long-member-name.o").unwrap();
        let d = extract_member(&bytes, &arc, "very-long-member-name.o").unwrap();
        assert_eq!(d, b"BB");
        assert_eq!(m.size, 2);
    }

    #[test]
    fn replace_and_delete() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("libfoo.a");
        let n = replace_members(
            &path,
            &[
                NewMember {
                    name: "x.o".into(),
                    data: b"1".to_vec(),
                    mode: None,
                },
                NewMember {
                    name: "y.o".into(),
                    data: b"22".to_vec(),
                    mode: None,
                },
            ],
        )
        .unwrap();
        assert_eq!(n, 2);
        // replace x.o
        let n2 = replace_members(
            &path,
            &[NewMember {
                name: "x.o".into(),
                data: b"333".to_vec(),
                mode: None,
            }],
        )
        .unwrap();
        assert_eq!(n2, 0);
        let (_d, arc) = read_archive(&path).unwrap();
        assert_eq!(arc.names(), vec!["x.o", "y.o"]);
        let xd = extract_member(&_d, &arc, "x.o").unwrap();
        assert_eq!(xd, b"333");
        // delete y.o
        let mut names = HashSet::new();
        names.insert("y.o".into());
        let removed = delete_members(&path, &names).unwrap();
        assert_eq!(removed, 1);
        let (_d2, arc2) = read_archive(&path).unwrap();
        assert_eq!(arc2.names(), vec!["x.o"]);
    }

    #[test]
    fn missing_member_errors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("e.a");
        replace_members(
            &path,
            &[NewMember {
                name: "only.o".into(),
                data: vec![],
                mode: None,
            }],
        )
        .unwrap();
        let mut names = HashSet::new();
        names.insert("nope.o".into());
        assert_eq!(delete_members(&path, &names).unwrap(), 0);
    }
}
