//! The gateway binary must be able to report which version it is running.

use std::process::Command;

#[test]
fn version_flag_prints_the_crate_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_pakrr-gateway"))
        .arg("--version")
        .output()
        .expect("pakrr-gateway binary should be runnable");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "`pakrr-gateway --version` exited with {}\nstdout: {stdout}\nstderr: {stderr}",
        output.status
    );

    assert_eq!(
        stdout.trim(),
        format!("pakrr-gateway {}", env!("CARGO_PKG_VERSION")),
        "`pakrr-gateway --version` should print the crate version"
    );
}
