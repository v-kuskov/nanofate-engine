use std::{fs, process::Command};

use tempfile::tempdir;

#[test]
fn build_with_a_bare_manifest_path() {
    let dir = tempdir().unwrap();
    fs::create_dir_all(dir.path().join("assets")).unwrap();
    fs::write(dir.path().join("assets/a.txt"), b"alpha").unwrap();
    fs::write(
        dir.path().join("pack.toml"),
        r#"
[pack]
name = "bare"
version = 1
"#,
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_packer"))
        .current_dir(dir.path())
        .args(["build", "--manifest", "pack.toml", "--out", "bare.pak"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(dir.path().join("bare.pak").is_file());
}

#[test]
fn build_rejects_a_compression_section() {
    let dir = tempdir().unwrap();
    fs::create_dir_all(dir.path().join("assets")).unwrap();
    fs::write(dir.path().join("assets/a.txt"), b"alpha").unwrap();
    fs::write(
        dir.path().join("pack.toml"),
        r#"
[pack]
name = "compressed"
version = 1

[compression]
default = "stored"
"#,
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_packer"))
        .current_dir(dir.path())
        .args(["build", "--manifest", "pack.toml", "--out", "rejected.pak"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unknown field `compression`"),
        "the error names the unknown section: {stderr}"
    );
    assert!(!dir.path().join("rejected.pak").exists());
}

#[test]
fn build_list_verify_and_extract() {
    let dir = tempdir().unwrap();
    let assets = dir.path().join("assets");
    fs::create_dir_all(assets.join("sub")).unwrap();
    fs::write(assets.join("a.txt"), b"alpha").unwrap();
    fs::write(assets.join("sub/b.bin"), vec![7_u8; 100_000]).unwrap();
    let manifest = dir.path().join("pack.toml");
    fs::write(
        &manifest,
        r#"
[pack]
name = "test"
version = 3
"#,
    )
    .unwrap();

    let pack = dir.path().join("game.pak");
    let output = Command::new(env!("CARGO_BIN_EXE_packer"))
        .args(["build", "--manifest"])
        .arg(&manifest)
        .args(["--root"])
        .arg(&assets)
        .args(["--out"])
        .arg(&pack)
        .arg("--verify")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(pack.is_file());

    let second = dir.path().join("game-2.pak");
    let output = Command::new(env!("CARGO_BIN_EXE_packer"))
        .args(["build", "--manifest"])
        .arg(&manifest)
        .args(["--root"])
        .arg(&assets)
        .args(["--out"])
        .arg(&second)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read(&pack).unwrap(), fs::read(&second).unwrap());

    let output = Command::new(env!("CARGO_BIN_EXE_packer"))
        .arg("list")
        .arg(&pack)
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("format_version 6"));
    assert!(text.contains("pack_version 3"));
    assert!(text.contains("entry_count 2"));

    let output = Command::new(env!("CARGO_BIN_EXE_packer"))
        .args(["verify"])
        .arg(&pack)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let extracted = dir.path().join("extracted");
    let output = Command::new(env!("CARGO_BIN_EXE_packer"))
        .args(["extract", "--out"])
        .arg(&extracted)
        .arg(&pack)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read(extracted.join("a.txt")).unwrap(), b"alpha");
    assert_eq!(
        fs::read(extracted.join("sub/b.bin")).unwrap(),
        vec![7_u8; 100_000]
    );
}
