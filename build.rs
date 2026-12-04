use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=TRUESIGHT_GIT_SHA_OVERRIDE");
    println!("cargo:rerun-if-env-changed=TRUESIGHT_BUILD_DATE_OVERRIDE");

    let git_sha = env_or_git(
        "TRUESIGHT_GIT_SHA_OVERRIDE",
        &["rev-parse", "--short=12", "HEAD"],
    )
    .unwrap_or_else(|| "unknown".to_owned());
    let build_date = env_or_git(
        "TRUESIGHT_BUILD_DATE_OVERRIDE",
        &["show", "-s", "--format=%cI", "HEAD"],
    )
    .map(|value| format_build_date(&value))
    .unwrap_or_else(|| "unknown".to_owned());

    println!("cargo:rustc-env=TRUESIGHT_GIT_SHA={git_sha}");
    println!("cargo:rustc-env=TRUESIGHT_BUILD_DATE={build_date}");
}

fn env_or_git(key: &str, args: &[&str]) -> Option<String> {
    if let Ok(value) = std::env::var(key) {
        let value = value.trim().to_owned();
        if !value.is_empty() {
            return Some(value);
        }
    }

    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    if value.is_empty() { None } else { Some(value) }
}

/// Nix flakes expose `lastModifiedDate` as `YYYYMMDDHHMMSS`; make that
/// human-readable while leaving already-formatted dates alone.
fn format_build_date(value: &str) -> String {
    if value.len() == 14 && value.bytes().all(|byte| byte.is_ascii_digit()) {
        format!(
            "{}-{}-{}T{}:{}:{}Z",
            &value[0..4],
            &value[4..6],
            &value[6..8],
            &value[8..10],
            &value[10..12],
            &value[12..14]
        )
    } else {
        value.to_owned()
    }
}
