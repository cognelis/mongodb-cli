use assert_cmd::Command;
use serde_json::Value;
use std::{fs, path::Path, time::Duration};

const APP: &str = "mongodb-cli";
const COUNT: usize = 9;

fn cli(home: &Path) -> Command {
    let mut command = Command::cargo_bin(APP).unwrap();
    command
        .env("HOME", home)
        .env("CLAUDE_CONFIG_DIR", home.join("custom-claude"))
        .env("MONGODB_CLI_CONFIG", home.join("broken.toml"))
        .args(["--profile", "does-not-exist", "--output", "json", "skills"])
        .timeout(Duration::from_secs(10));
    command
}

fn status(home: &Path, target: &str) -> Vec<Value> {
    let output = cli(home)
        .args(["status", "--target", target])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(envelope["command"], "skills.status");
    envelope["data"].as_array().unwrap().clone()
}

#[test]
fn status_is_read_only_and_works_with_invalid_configuration() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join("broken.toml"), "TOP_SECRET = [invalid").unwrap();
    let rows = status(home.path(), "codex");
    assert_eq!(rows.len(), COUNT);
    for row in rows {
        assert_eq!(row["status"], "missing");
        assert_eq!(row["bundledVersion"], env!("CARGO_PKG_VERSION"));
        assert!(
            row["missingFiles"]
                .as_array()
                .unwrap()
                .iter()
                .any(|file| file == "SKILL.md")
        );
        assert!(!row.to_string().contains("TOP_SECRET"));
    }
    assert!(!home.path().join(".agents").exists());
    assert_eq!(
        fs::read_to_string(home.path().join("broken.toml")).unwrap(),
        "TOP_SECRET = [invalid"
    );
}

#[test]
fn status_detects_same_version_edits_missing_files_and_unreadable_files() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join("broken.toml"), "invalid = [").unwrap();
    cli(home.path())
        .args(["install", "--target", "codex"])
        .assert()
        .success();
    assert!(
        status(home.path(), "codex")
            .iter()
            .all(|row| row["status"] == "current")
    );
    let dir = home.path().join(".agents/skills").join(APP);
    let original = fs::read_to_string(dir.join("SKILL.md")).unwrap();
    let edited = format!("{original}\nLocal custom instructions.\n");
    fs::write(dir.join("SKILL.md"), &edited).unwrap();
    fs::remove_file(dir.join("agents/openai.yaml")).unwrap();
    fs::write(dir.join("unmanaged.txt"), "keep me").unwrap();
    let rows = status(home.path(), "codex");
    let core = rows.iter().find(|row| row["skill"] == APP).unwrap();
    assert_eq!(core["status"], "different");
    assert_eq!(core["installedVersion"], env!("CARGO_PKG_VERSION"));
    assert_eq!(core["changedFiles"], serde_json::json!(["SKILL.md"]));
    assert_eq!(
        core["missingFiles"],
        serde_json::json!(["agents/openai.yaml"])
    );
    assert_eq!(fs::read_to_string(dir.join("SKILL.md")).unwrap(), edited);
    assert_eq!(
        fs::read_to_string(dir.join("unmanaged.txt")).unwrap(),
        "keep me"
    );
    fs::remove_file(dir.join("SKILL.md")).unwrap();
    fs::create_dir(dir.join("SKILL.md")).unwrap();
    let rows = status(home.path(), "codex");
    let core = rows.iter().find(|row| row["skill"] == APP).unwrap();
    assert_eq!(core["status"], "unreadable");
    assert_eq!(core["unreadableFiles"], serde_json::json!(["SKILL.md"]));
    let rows = status(home.path(), "claude");
    assert_eq!(rows.len(), COUNT);
    assert!(
        rows.iter()
            .all(|row| row["path"].as_str().unwrap().contains("custom-claude"))
    );
    assert!(!home.path().join("custom-claude").exists());
}

#[test]
fn show_writes_exact_bundled_markdown_with_either_spelling() {
    let home = tempfile::tempdir().unwrap();
    for spelling in ["skill", "skills"] {
        let output = Command::cargo_bin(APP)
            .unwrap()
            .env("HOME", home.path())
            .args(["--profile", "missing", spelling, "show"])
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert_eq!(
            output.stdout.as_slice(),
            include_bytes!("../../../plugins/mongodb-cli/skills/mongodb-cli/SKILL.md")
        );
    }
    assert!(fs::read_dir(home.path()).unwrap().next().is_none());
}

#[test]
fn local_config_use_and_auth_status_need_no_service() {
    let home = tempfile::tempdir().unwrap();
    let config = home.path().join("config.toml");
    let run = |args: &[&str]| {
        let output = Command::cargo_bin(APP)
            .unwrap()
            .env("HOME", home.path())
            .env("MONGODB_CLI_CONFIG", &config)
            .env("MONGODB_CLI_CREDENTIAL_STORE", "file")
            .env_remove("MONGODB_URI")
            .args(["--output", "json"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    run(&["profile", "add", "fixture"]);
    assert_eq!(
        run(&["config", "use", "fixture"])["data"]["currentProfile"],
        "fixture"
    );
    let data = run(&["auth", "status"])["data"].clone();
    assert_eq!(data["verified"], false);
    assert_eq!(data["profile"], "fixture");
}

#[cfg(unix)]
#[test]
fn unsafe_managed_paths_are_reported_and_left_untouched() {
    use std::os::unix::fs::symlink;
    let home = tempfile::tempdir().unwrap();
    let external = tempfile::tempdir().unwrap();
    let skills = home.path().join(".agents/skills");
    fs::create_dir_all(&skills).unwrap();
    let dir = skills.join(APP);
    let install = || {
        cli(home.path())
            .args(["install", "--target", "codex"])
            .output()
            .unwrap()
    };
    let unreadable = || {
        let rows = status(home.path(), "codex");
        assert_eq!(
            rows.iter().find(|row| row["skill"] == APP).unwrap()["status"],
            "unreadable"
        );
        assert!(!install().status.success());
    };
    symlink(external.path(), &dir).unwrap();
    unreadable();
    assert_eq!(fs::read_dir(external.path()).unwrap().count(), 0);
    fs::remove_file(&dir).unwrap();
    assert!(install().status.success());
    fs::remove_dir_all(dir.join("agents")).unwrap();
    symlink(external.path(), dir.join("agents")).unwrap();
    unreadable();
    assert!(!external.path().join("openai.yaml").exists());
    fs::remove_file(dir.join("agents")).unwrap();
    assert!(install().status.success());
    fs::remove_file(dir.join("SKILL.md")).unwrap();
    symlink(external.path().join("missing"), dir.join("SKILL.md")).unwrap();
    unreadable();
    fs::remove_file(dir.join("SKILL.md")).unwrap();
    assert!(
        std::process::Command::new("mkfifo")
            .arg(dir.join("SKILL.md"))
            .status()
            .unwrap()
            .success()
    );
    unreadable();
    fs::remove_file(dir.join("SKILL.md")).unwrap();
    assert!(install().status.success());
    assert_eq!(
        status(home.path(), "codex")
            .iter()
            .find(|row| row["skill"] == APP)
            .unwrap()["status"],
        "current"
    );
    assert!(!home.path().join("custom-claude").exists());
}

#[test]
fn all_targets_are_checked_before_replacing_local_edits() {
    let home = tempfile::tempdir().unwrap();
    cli(home.path())
        .args(["install", "--target", "all"])
        .assert()
        .success();
    let edited = home
        .path()
        .join(".agents/skills")
        .join(APP)
        .join("SKILL.md");
    fs::write(&edited, "local edits").unwrap();
    let unreadable = home
        .path()
        .join("custom-claude/skills")
        .join(APP)
        .join("SKILL.md");
    fs::remove_file(&unreadable).unwrap();
    fs::create_dir(&unreadable).unwrap();
    cli(home.path())
        .args(["install", "--target", "all"])
        .assert()
        .failure();
    assert_eq!(fs::read_to_string(edited).unwrap(), "local edits");
    assert!(unreadable.is_dir());
}

#[test]
fn target_catalog_aliases_and_exclusive_custom_root() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let run = |args: &[&str]| -> Value {
        let output = cli(home).args(args).assert().success();
        serde_json::from_slice(&output.get_output().stdout).unwrap()
    };
    let catalog = run(&["targets"]);
    let rows = catalog["data"].as_array().unwrap();
    assert_eq!(catalog["command"], "skills.targets");
    for (name, root) in [
        ("agents", ".agents/skills"),
        ("cursor", ".agents/skills"),
        ("codex", ".agents/skills"),
        ("claude", "custom-claude/skills"),
        ("trae-cn", ".trae-cn/skills"),
        ("antigravity", ".gemini/config/skills"),
    ] {
        let row = rows.iter().find(|r| r["target"] == name).unwrap();
        assert_eq!(row["path"], home.join(root).to_string_lossy().as_ref());
    }
    assert_eq!(status(home, "both").len(), COUNT * 2);
    assert!(!home.join(".agents").exists());
    let dir = home.join("project with spaces/custom");
    let path = dir.to_str().unwrap();
    cli(home)
        .args(["install", "--dir", path, "--target", "all"])
        .assert()
        .code(2);
    cli(home).args(["install", "--dir", ""]).assert().code(2);
    let plan = run(&["install", "--dir", path, "--dry-run"]);
    assert_eq!(plan["command"], "skills.plan");
    assert_eq!(plan["data"][0]["status"], "missing");
    assert!(!dir.exists());
    assert_eq!(
        run(&["install", "--dir", path])["data"]
            .as_array()
            .unwrap()
            .len(),
        COUNT
    );
    assert!(dir.join(APP).join("SKILL.md").is_file());
    assert!(!dir.join(APP).join("agents/openai.yaml").exists());
    assert_eq!(
        run(&["status", "--dir", path])["data"][0]["agent"],
        "custom"
    );
    assert_eq!(
        run(&["install", "--dir", path])["data"][0]["status"],
        "unchanged"
    );
    run(&["install", "--target", "gemini"]);
    assert!(
        home.join(".agents/skills")
            .join(APP)
            .join("agents/openai.yaml")
            .is_file()
    );
    assert!(
        status(home, "codex")
            .iter()
            .all(|r| r["status"] == "current")
    );
    assert!(!home.join("custom-claude").exists());
    run(&["install", "--target", "trae-cn"]);
    assert!(
        home.join(".trae-cn/skills")
            .join(APP)
            .join("SKILL.md")
            .is_file()
    );
}

#[test]
fn refuses_conflicting_target_manifests_before_install() {
    let home = tempfile::tempdir().unwrap();
    cli(home.path())
        .env("CLAUDE_CONFIG_DIR", home.path().join(".agents"))
        .arg("install")
        .assert()
        .failure();
    assert!(!home.path().join(".agents").exists());
}

#[cfg(unix)]
#[test]
fn rejects_a_linked_custom_root_even_when_the_skill_is_missing() {
    let home = tempfile::tempdir().unwrap();
    let external = tempfile::tempdir().unwrap();
    let root = home.path().join("link");
    std::os::unix::fs::symlink(external.path(), &root).unwrap();
    cli(home.path())
        .args(["install", "--dir"])
        .arg(&root)
        .assert()
        .failure();
    assert!(!external.path().join(APP).exists());
}

#[test]
fn check_reports_every_target_even_when_only_one_file_differs() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let output = cli(root).args(["status", "--check"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["data"], serde_json::json!(status(root, "all")));
    assert!(!root.join(".agents").exists());
    cli(root).arg("install").assert().success();
    cli(root).args(["status", "--check"]).assert().success();
    let file = root.join("custom-claude/skills/mongodb-cli-setup/SKILL.md");
    fs::write(&file, "edited").unwrap();
    let report = root.join("report.json");
    cli(root)
        .args(["status", "--check", "--out-file"])
        .arg(&report)
        .assert()
        .code(1)
        .stdout("")
        .stderr("");
    let result: Value = serde_json::from_slice(&fs::read(report).unwrap()).unwrap();
    assert_eq!(result["data"], serde_json::json!(status(root, "all")));
    cli(root)
        .args(["status", "--check", "--target", "codex"])
        .assert()
        .success();
    assert_eq!(fs::read_to_string(file).unwrap(), "edited");
    cli(root).args(["install", "--check"]).assert().code(2);
}

#[test]
fn skill_receipt_conflicts_fail_before_writing_any_target() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let file = root.join("custom-claude/skills/mongodb-cli-setup/SKILL.md");
    for args in [&["status"][..], &["install", "--dry-run"], &["install"]] {
        cli(root)
            .args(args)
            .arg("--out-file")
            .arg(&file)
            .assert()
            .code(2);
        assert!(!file.exists());
        assert!(!root.join(".agents").exists());
    }
    let skills = root.join(".agents/skills");
    cli(root)
        .args(["install", "--target", "codex"])
        .assert()
        .success();
    let meta = skills.join(APP).join("agents/openai.yaml");
    let original = fs::read(&meta).unwrap();
    #[cfg(unix)]
    let meta = {
        let alias = root.join("alias");
        std::os::unix::fs::symlink(&skills, &alias).unwrap();
        alias.join(APP).join("agents/openai.yaml")
    };
    cli(root)
        .args(["install", "--target", "codex"])
        .args(["--dry-run", "--out-file"])
        .arg(&meta)
        .assert()
        .code(2);
    assert_eq!(fs::read(meta).unwrap(), original);
}
