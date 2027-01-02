# SigmaOS-binutils

GNU binutils-inspired static archive (ar) tool — archive parse/create/list/extract/delete with long-name table and thin-archive support

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-binutils`
- **Depends on:** none declared
- **Test evidence:** `7 tests green (parse/build/roundtrip/thin/long-names/truncation/replace/delete); GNU ar interop verified both directions`
- **Next milestone:** symbol table (/SYM64/) generation for linker use, thin-archive creation, ranlib index

## Modules

- `ar`
- `ops`

## Overview

`ar(1)`-compatible static archive tool for SigmaOS — parse, create,
extract, replace, and delete members of `!<arch>` libraries with GNU
long-name table and thin-archive support.

- **Category:** Compilers / toolchain
- **Engine:** compiler_toolchain
- **Language:** Rust
- **License:** GPL-3.0-or-later
- **Provides:** `sigmaos-binutils`

## Features

- Full `!<arch>` parser: member headers, GNU `//` long-name table,
  `/<offset>` name references, BSD `#1/` extended names, 2-byte alignment,
  special symbol-table members
- `!<thin>` thin-archive detection and path-member semantics
- Archive builder with automatic long-name table emission
- Atomic replace/delete (tmp file + rename)
- CLI: `t` list, `p` print, `x` extract, `r` add/replace, `d` delete,
  `--json`, `--output`
- Verified interop with GNU `ar` in both directions

## Scope note

ELF inspection lives in `SigmaOS-elf-utilities` and
`SigmaOS-elf-symbol-management` — this repo owns the archive half of
binutils only.

## Build & Test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```

## Usage

```sh
sigmaos_binutils ar t libfoo.a                 # list members
sigmaos_binutils ar p libfoo.a foo.o          # print member to stdout
sigmaos_binutils ar x libfoo.a --output out/  # extract all
sigmaos_binutils ar r libfoo.a new.o other.o  # add/replace
sigmaos_binutils ar d libfoo.a old.o          # delete
sigmaos_binutils ar t libfoo.a --json
```

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector & registry
- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet status & agent guide
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-binutils)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
