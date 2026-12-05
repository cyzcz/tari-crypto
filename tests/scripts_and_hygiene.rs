// Copyright 2026 The Tari Project
// SPDX-License-Identifier: BSD-3-Clause

//! Regression tests for repository scripts, CI configuration invariants, and rustdoc link hygiene.

use std::{fs, path::PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[cfg(unix)]
mod unix_script_tests {
    use std::{
        env,
        fs,
        os::unix::fs::PermissionsExt,
        path::{Path, PathBuf},
        process::Command,
        sync::atomic::{AtomicU64, Ordering},
    };

    use super::repo_root;

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(prefix: &str) -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let path = env::temp_dir().join(format!("tari_crypto_{prefix}_{}_{id}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn write_executable(path: &Path, content: &str) {
        fs::write(path, content).expect("write script");
        let mut perms = fs::metadata(path).expect("metadata").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms).expect("chmod +x");
    }

    /// Installs a minimal `jq` shim into `bin_dir` only when `jq` is not already available in `PATH`.
    fn ensure_jq_available(bin_dir: &Path) {
        let has_jq = Command::new("jq")
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if has_jq {
            return;
        }
        let shim = r#"#!/usr/bin/env python3
import json, sys
query = sys.argv[-1]
skip_dsym = 'contains("dSYM")' in query
for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    obj = json.loads(line)
    if obj.get("profile", {}).get("test") is True:
        for fn in obj.get("filenames", []):
            if skip_dsym and "dSYM" in fn:
                continue
            print(fn)
"#;
        write_executable(&bin_dir.join("jq"), shim);
    }

    #[test]
    fn test_coverage_script_prefixes_every_test_binary_with_object_flag() {
        let tmp = TempDir::new("cov_multi_bin");
        let bin_dir = tmp.path().join("bin");
        let work_dir = tmp.path().join("repo");
        fs::create_dir_all(&bin_dir).unwrap();
        fs::create_dir_all(&work_dir).unwrap();
        ensure_jq_available(&bin_dir);

        let src_script = fs::read_to_string(repo_root().join("test_coverage.sh")).unwrap();
        let script_path = work_dir.join("test_coverage.sh");
        write_executable(&script_path, &src_script);

        let args_log = tmp.path().join("cov_args.log");
        let fake_cargo = format!(
            r#"#!/bin/bash
set -euo pipefail
if [ "${{1:-}}" = "+stable" ] || [ "${{1:-}}" = "+nightly" ]; then
    shift
fi
case "${{1:-}}" in
    test)
        if [[ " $* " == *" --no-run "* ]]; then
            printf '%s\n' '{{"profile":{{"test":false}},"filenames":["/fake/lib.rlib"]}}'
            printf '%s\n' '{{"profile":{{"test":true}},"filenames":["/fake/bin dir/unit_bin","/fake/bin dir/integ_bin","/fake/bin dir/unit.dSYM"]}}'
        else
            printf 'profraw' > ./cov_raw/tari_crypto-1.profraw
        fi
        ;;
    profdata)
        shift
        if [ "${{1:-}}" = "--" ]; then shift; fi
        while [ $# -gt 0 ]; do
            if [ "$1" = "-o" ]; then
                printf 'profdata' > "$2"
                shift 2
            else
                shift
            fi
        done
        ;;
    cov)
        shift
        if [ "${{1:-}}" = "--" ]; then shift; fi
        subcmd="$1"
        shift
        {{
            printf 'SUBCMD=%s\n' "$subcmd"
            for arg in "$@"; do
                printf 'ARG=%s\n' "$arg"
            done
        }} >> "{log}"
        printf 'TN:\n'
        ;;
    *)
        exit 1
        ;;
esac
"#,
            log = args_log.display()
        );
        write_executable(&bin_dir.join("cargo"), &fake_cargo);

        let path_env = format!("{}:{}", bin_dir.display(), env::var("PATH").unwrap_or_default());
        let output = Command::new("/bin/bash")
            .arg(&script_path)
            .current_dir(&work_dir)
            .env("PATH", &path_env)
            .env("SKIP_HTML", "1")
            .env("RUSTUP_TOOLCHAIN", "stable")
            .output()
            .expect("run test_coverage.sh");

        assert!(
            output.status.success(),
            "test_coverage.sh failed: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );

        let logged = fs::read_to_string(&args_log).expect("read logged cargo cov args");
        let lines: Vec<&str> = logged.lines().collect();
        assert!(
            lines.windows(4).any(|w| w ==
                [
                    "ARG=-object",
                    "ARG=/fake/bin dir/unit_bin",
                    "ARG=-object",
                    "ARG=/fake/bin dir/integ_bin"
                ]),
            "expected every test binary to be preceded by -object with spaces preserved, got:\n{logged}"
        );
        assert!(
            !logged.contains("unit.dSYM"),
            "dSYM bundle must be excluded from -object arguments:\n{logged}"
        );
    }

    #[test]
    fn test_coverage_script_fails_closed_when_tests_or_binaries_fail() {
        let tmp = TempDir::new("cov_fail_closed");
        let bin_dir = tmp.path().join("bin");
        let work_dir = tmp.path().join("repo");
        fs::create_dir_all(&bin_dir).unwrap();
        fs::create_dir_all(&work_dir).unwrap();
        ensure_jq_available(&bin_dir);

        let src_script = fs::read_to_string(repo_root().join("test_coverage.sh")).unwrap();
        let script_path = work_dir.join("test_coverage.sh");
        write_executable(&script_path, &src_script);

        // Case 1: test execution exits non-zero while SKIP_HTML=1 is set.
        let failing_test_cargo = r#"#!/bin/bash
if [ "${1:-}" = "+stable" ] || [ "${1:-}" = "+nightly" ]; then
    shift
fi
if [ "${1:-}" = "test" ]; then
    if [[ " $* " == *" --no-run "* ]]; then
        printf '%s\n' '{"profile":{"test":true},"filenames":["/fake/unit_bin"]}'
        exit 0
    fi
    exit 101
fi
exit 0
"#;
        write_executable(&bin_dir.join("cargo"), failing_test_cargo);

        let path_env = format!("{}:{}", bin_dir.display(), env::var("PATH").unwrap_or_default());
        let status = Command::new("/bin/bash")
            .arg(&script_path)
            .current_dir(&work_dir)
            .env("PATH", &path_env)
            .env("SKIP_HTML", "1")
            .env("RUSTUP_TOOLCHAIN", "stable")
            .status()
            .expect("run test_coverage.sh on failing test");
        assert!(
            !status.success(),
            "test_coverage.sh must exit non-zero when cargo test fails under SKIP_HTML=1"
        );

        // Case 2: zero test binaries emitted by --no-run.
        let empty_bins_cargo = r#"#!/bin/bash
exit 0
"#;
        write_executable(&bin_dir.join("cargo"), empty_bins_cargo);
        let status_empty = Command::new("/bin/bash")
            .arg(&script_path)
            .current_dir(&work_dir)
            .env("PATH", &path_env)
            .env("SKIP_HTML", "1")
            .env("RUSTUP_TOOLCHAIN", "stable")
            .status()
            .expect("run test_coverage.sh on empty binaries");
        assert!(
            !status_empty.success(),
            "test_coverage.sh must exit non-zero when no test binaries are produced"
        );
    }

    #[test]
    fn file_license_check_fails_on_errors_and_handles_subdirectories() {
        let root = repo_root();
        let script_body = fs::read_to_string(root.join("scripts/file_license_check.sh")).unwrap();

        let tmp = TempDir::new("license_check");
        let bin_dir = tmp.path().join("bin");
        let fake_repo = tmp.path().join("repo");
        fs::create_dir_all(&bin_dir).unwrap();
        fs::create_dir_all(fake_repo.join("scripts")).unwrap();
        fs::create_dir_all(fake_repo.join("src")).unwrap();

        let copied_script = fake_repo.join("scripts/file_license_check.sh");
        write_executable(&copied_script, &script_body);

        // Case 1: When rg fails with exit status 2 against an empty .license.ignore, script must fail closed.
        fs::write(fake_repo.join(".license.ignore"), "").unwrap();
        write_executable(&bin_dir.join("rg"), "#!/bin/bash\nexit 2\n");

        let path_env = format!("{}:{}", bin_dir.display(), env::var("PATH").unwrap_or_default());
        let err_status = Command::new("/bin/bash")
            .arg(&copied_script)
            .current_dir(&fake_repo)
            .env("PATH", &path_env)
            .status()
            .expect("run file_license_check.sh with failing rg");
        assert!(
            !err_status.success(),
            "file_license_check.sh must fail closed when ripgrep exits with an error (>=2)"
        );

        // Case 2: Missing .license.ignore must fail closed instead of silently exiting 0 when diff writes to stderr.
        fs::remove_file(fake_repo.join(".license.ignore")).unwrap();
        write_executable(&bin_dir.join("rg"), "#!/bin/bash\nexit 1\n");
        let missing_ignore_status = Command::new("/bin/bash")
            .arg(&copied_script)
            .current_dir(&fake_repo)
            .env("PATH", &path_env)
            .status()
            .expect("run file_license_check.sh without .license.ignore");
        assert!(
            !missing_ignore_status.success(),
            "file_license_check.sh must fail closed when .license.ignore is missing"
        );

        // Case 3: Invoking from scripts/ subdirectory must anchor to repo root, enforce LC_ALL=C ordering, and pass
        // with zero stderr when unlicensed files match .license.ignore.
        fs::write(
            fake_repo.join(".license.ignore"),
            "./LICENSE\n./src/a_b.rs\n./src/ab.rs\n",
        )
        .unwrap();
        write_executable(
            &bin_dir.join("rg"),
            "#!/bin/bash\nprintf './src/ab.rs\\n./LICENSE\\n./src/a_b.rs\\n'\nexit 0\n",
        );
        let subdir_out = Command::new("/bin/bash")
            .arg(&copied_script)
            .current_dir(fake_repo.join("scripts"))
            .env("PATH", &path_env)
            .env("LC_ALL", "en_US.UTF-8")
            .output()
            .expect("run file_license_check.sh from scripts/");
        assert!(
            subdir_out.status.success() && subdir_out.stderr.is_empty(),
            "file_license_check.sh must succeed cleanly from scripts/: status={} stdout={} stderr={}",
            subdir_out.status,
            String::from_utf8_lossy(&subdir_out.stdout),
            String::from_utf8_lossy(&subdir_out.stderr)
        );
    }
}

#[test]
fn cargo_config_workflows_and_rustdoc_links_are_sound() {
    let root = repo_root();

    let cargo_cfg = fs::read_to_string(root.join(".cargo/config.toml")).expect("read .cargo/config.toml");
    for line in cargo_cfg.lines() {
        assert!(
            !(line.contains("--all-features") && line.contains("--no-default-features")),
            ".cargo/config.toml line combines --all-features with --no-default-features (making --no-default-features \
             a no-op): {line}"
        );
    }

    let pr_title_wf = fs::read_to_string(root.join(".github/workflows/pr_title.yml")).expect("read pr_title.yml");
    assert!(
        !pr_title_wf.contains("echo \"$PR_TITLE\""),
        "pr_title.yml must use printf rather than echo \"$PR_TITLE\" to avoid flag/escape interpretation"
    );

    let test_wf = fs::read_to_string(root.join(".github/workflows/test.yml")).expect("read test.yml");
    assert!(
        test_wf.contains("--no-default-features"),
        "test.yml must run cargo test with --no-default-features"
    );

    let keys_rs = fs::read_to_string(root.join("src/keys.rs")).expect("read src/keys.rs");
    assert!(
        !keys_rs.contains("(trait.SecretKey.html)"),
        "src/keys.rs should use intra-doc [SecretKey] links without redundant .html targets"
    );

    let constants_rs =
        fs::read_to_string(root.join("src/ristretto/constants.rs")).expect("read src/ristretto/constants.rs");
    assert!(
        !constants_rs.contains("Struct.RistrettoPoint.html") &&
            !constants_rs.contains("Const.ristretto_nums_points().html"),
        "src/ristretto/constants.rs must not contain broken relative .html rustdoc links"
    );
}
