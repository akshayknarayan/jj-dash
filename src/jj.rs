use anyhow::{Context, Result};
use std::path::Path;
use std::process::Command;

pub struct JjOutput {
    pub log: String,
    pub status: String,
}

fn run_colored(repo: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("jj")
        .arg("--color=always")
        .args(args)
        .current_dir(repo)
        .output()
        .with_context(|| format!("failed to run `jj {}`", args.join(" ")))?;

    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    if !output.status.success() {
        text.push_str(&String::from_utf8_lossy(&output.stderr));
    }
    Ok(text)
}

pub fn snapshot(repo: &Path) -> Result<JjOutput> {
    let log = run_colored(repo, &["log"])?;
    let status = run_colored(repo, &["status"])?;
    Ok(JjOutput { log, status })
}
