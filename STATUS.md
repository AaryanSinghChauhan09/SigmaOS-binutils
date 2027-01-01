# SigmaOS-binutils — Status

> **Last Inspected:** 2026-12-25 | **Component ID:** `sigmaos-binutils` | **License:** `GPL-3.0-or-later`

## 1. Current Working Status

- **Description:** Binutils: ar archives, ELF inspection
- **Working State**: Working — CLI verified end-to-end incl. GNU ar interop
- **Declared Maturity**: Beta
- **Test Evidence**: 7 tests green (member parse, build/parse roundtrip, thin archives, GNU long-name table, truncation/bad-magic errors, replace+delete ops); live interop: lists real `.a` files, GNU `ar` reads archives we write, member bytes identical
- **Next Milestone**: `/SYM64/` symbol-table generation (ranlib index), thin-archive creation (`ar rcT`), `ar s` index write, BSD `#1/` name edge cases
- **CI Workflows**: scaffold workflows present; candidate for `cargo test` matrix
- **Git State**: Local commit; GitHub repo creation pending (rate limit)

## 2. What's implemented

`!<arch>`/`!<thin>` parser (60-byte headers, GNU `//` long-name table, `/<offset>` refs, BSD `#1/` names, 2-byte member alignment, special `/`+`/SYM64/` members) · archive builder with automatic long-name table · `replace_members`/`delete_members` with atomic tmp+rename writes · `extract_member` incl. thin-archive path semantics · CLI `sigmaos-binutils ar t|p|x|r|d` with `--json`, `--output`.

## 3. Architecture

`ar` (format model+parser) / `ops` (create/extract/replace/delete) modules; pure safe Rust.

## 4. Honest limits & scope split

ELF inspection is intentionally NOT reimplemented here — `SigmaOS-elf-utilities` (ELF header/section/program-header parser) and `SigmaOS-elf-symbol-management` (symbol table parser) are published and own that scope. This component owns the `ar` static-archive half of binutils. Symbol-table (`/` and `/SYM64/`) members are parsed/skipped but not yet generated.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Beta`
- **Next milestone:** symbol table (/SYM64/) generation for linker use, thin-archive creation, ranlib index
- **Test evidence:** 7 tests green (parse/build/roundtrip/thin/long-names/truncation/replace/delete); GNU ar interop verified both directions
- Declared next milestone: symbol table (/SYM64/) generation for linker use, thin-archive creation, ranlib index
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
