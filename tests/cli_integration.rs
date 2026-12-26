// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use sigmaos_binutils_lib::{replace_members, NewMember};
use std::process::Command;

#[test]
fn cli_ar_roundtrip_and_version_aaa() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_sigmaos_binutils");
    let dir = tempfile::tempdir().unwrap();
    let arc = dir.path().join("libdemo.a");
    let src = dir.path().join("hello.o");
    let out_dir = dir.path().join("out");
    std::fs::write(&src, b"ELF_DUMMY").unwrap();

    // Act
    let ver = Command::new(bin).arg("--version").output().unwrap();
    let add = Command::new(bin)
        .args(["ar", "r", arc.to_str().unwrap(), src.to_str().unwrap()])
        .output()
        .unwrap();
    let list = Command::new(bin)
        .args(["ar", "t", arc.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    let ext = Command::new(bin)
        .args([
            "ar",
            "x",
            arc.to_str().unwrap(),
            "--output",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();

    // Assert
    assert!(ver.status.success());
    assert!(String::from_utf8_lossy(&ver.stdout).contains("sigmaos-binutils"));
    assert!(add.status.success());
    assert!(list.status.success());
    assert!(String::from_utf8_lossy(&list.stdout).contains("hello.o"));
    assert!(ext.status.success());
    assert_eq!(
        std::fs::read(out_dir.join("hello.o")).unwrap(),
        b"ELF_DUMMY"
    );
}

#[test]
fn cli_ar_extract_rejects_traversal_aaa() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_sigmaos_binutils");
    let dir = tempfile::tempdir().unwrap();
    let arc = dir.path().join("evil.a");
    replace_members(
        &arc,
        &[NewMember {
            name: "../escape.txt".into(),
            data: b"nope".to_vec(),
            mode: None,
        }],
    )
    .unwrap();

    // Act
    let out = Command::new(bin)
        .args([
            "ar",
            "x",
            arc.to_str().unwrap(),
            "--output",
            dir.path().to_str().unwrap(),
        ])
        .output()
        .unwrap();

    // Assert
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unsafe archive member path"));
}
