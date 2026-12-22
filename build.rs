//! Notes which commit the program was made from.
fn main() {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output();
    let commit = out
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=SUTGE_COMMIT={}", commit.trim());
    println!("cargo:rerun-if-changed=.git/logs/HEAD");
}
