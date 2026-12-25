//! SigmaOS-binutils — binutils-compatible archive (`ar`) tooling.
//!
//! Parses and manipulates `!<arch>` static libraries: list, extract,
//! create/replace, and delete members with GNU long-name table and
//! thin-archive support. ELF inspection is covered by the sibling
//! `SigmaOS-elf-utilities` / `SigmaOS-elf-symbol-management` components.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod ar;
pub mod ops;

pub use ar::{parse, ArError, Archive, ArchiveKind, Member};
pub use ops::{
    build, delete_members, extract_member, read_archive, replace_members, NewMember, OpError,
};

/// Errors raised by this component.
#[derive(Debug, thiserror::Error)]
pub enum BinutilsError {
    /// Archive parse failure.
    #[error("archive error: {0}")]
    Ar(#[from] ArError),
    /// Operation failure.
    #[error("operation error: {0}")]
    Op(#[from] OpError),
}

/// Result alias.
pub type BinutilsResult<T> = Result<T, BinutilsError>;
