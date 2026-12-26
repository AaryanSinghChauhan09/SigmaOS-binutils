//! `sigmaos-binutils` — `ar` archive CLI.

use sigmaos_binutils_lib::{
    delete_members, extract_member, read_archive, replace_members, NewMember,
};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
sigmaos-binutils — binutils ar(1)-compatible static archive tool

USAGE:
    sigmaos-binutils ar <OP> <ARCHIVE> [MEMBER]... [OPTIONS]

OPERATIONS:
    t   list member names
    p   print member contents to stdout
    x   extract members (all, or named) into --output DIR
    r   add/replace members from files (basename becomes member name)
    d   delete named members

OPTIONS:
    --output DIR   extraction directory (default: current directory)
    --dry-run      validate operation without modifying files
    --json         machine-readable output for 't'
    --version, -V  print version
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("sigmaos-binutils: {e}");
            ExitCode::FAILURE
        }
    }
}

fn opt_value(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn safe_member_rel(name: &str) -> Result<&Path, String> {
    let p = Path::new(name);
    if p.is_absolute()
        || p.components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(format!("unsafe archive member path rejected: '{name}'"));
    }
    Ok(p)
}

fn run(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{USAGE}");
        return Ok(());
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("sigmaos-binutils {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.first().map(String::as_str) != Some("ar") {
        print!("{USAGE}");
        return Err("expected 'ar' subcommand".into());
    }
    let rest = &args[1..];
    let op = rest.first().ok_or("missing operation")?;
    let archive_path = rest.get(1).ok_or("missing archive path")?;
    let mut members: Vec<String> = Vec::new();
    let mut i = 2;
    while i < rest.len() {
        if rest[i] == "--output" {
            i += 2;
            continue;
        }
        if rest[i].starts_with("--") {
            i += 1;
            continue;
        }
        members.push(rest[i].clone());
        i += 1;
    }
    let json = args.iter().any(|a| a == "--json");
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let out_dir = opt_value(args, "--output")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let path = Path::new(archive_path);

    match op.as_str() {
        "t" => {
            let (_d, arc) = read_archive(path).map_err(|e| e.to_string())?;
            let names = arc.names();
            if json {
                println!("{}", serde_json::to_string_pretty(&names).unwrap());
            } else {
                for n in &names {
                    println!("{n}");
                }
            }
        }
        "p" => {
            let name = members.first().ok_or("p needs a member name")?;
            let (d, arc) = read_archive(path).map_err(|e| e.to_string())?;
            let bytes = extract_member(&d, &arc, name).map_err(|e| e.to_string())?;
            use std::io::Write;
            std::io::stdout()
                .write_all(&bytes)
                .map_err(|e| e.to_string())?;
        }
        "x" => {
            let (d, arc) = read_archive(path).map_err(|e| e.to_string())?;
            let targets: Vec<String> = if members.is_empty() {
                arc.names()
            } else {
                members.clone()
            };
            for name in &targets {
                let rel = safe_member_rel(name)?;
                let bytes = extract_member(&d, &arc, name).map_err(|e| e.to_string())?;
                let dest = out_dir.join(rel);
                if dry_run {
                    eprintln!("dry-run: x {name} ({} bytes)", bytes.len());
                    continue;
                }
                fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                fs::write(&dest, &bytes).map_err(|e| e.to_string())?;
                eprintln!("x {name}");
            }
        }
        "r" => {
            if members.is_empty() {
                return Err("r needs at least one file".into());
            }
            let mut news = Vec::new();
            for f in &members {
                let p = Path::new(f);
                let name = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .ok_or_else(|| format!("bad file name '{f}'"))?
                    .to_string();
                let data = fs::read(p).map_err(|e| format!("{f}: {e}"))?;
                news.push(NewMember {
                    name,
                    data,
                    mode: None,
                });
            }
            let added = replace_members(path, &news).map_err(|e| e.to_string())?;
            println!("{added} member(s) added/replaced");
        }
        "d" => {
            if members.is_empty() {
                return Err("d needs member names".into());
            }
            let set: HashSet<String> = members.into_iter().collect();
            let removed = delete_members(path, &set).map_err(|e| e.to_string())?;
            println!("{removed} member(s) deleted");
        }
        _ => {
            print!("{USAGE}");
            return Err(format!("unknown operation '{op}'"));
        }
    }
    Ok(())
}
