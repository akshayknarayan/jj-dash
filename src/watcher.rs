use anyhow::{Context, Result};
use notify_debouncer_mini::notify::RecursiveMode;
use notify_debouncer_mini::{new_debouncer, Debouncer};
use std::path::Path;
use std::time::Duration;

const DEBOUNCE: Duration = Duration::from_millis(300);

// Top-level directories whose churn is never repo state and would otherwise
// flood both inotify watches and the refresh signal (e.g. a running build).
const EXCLUDED_TOP_LEVEL: &[&str] = &["target", "node_modules", ".git", ".claude"];

/// Watches `repo_path` recursively (skipping [`EXCLUDED_TOP_LEVEL`] entries)
/// and invokes `on_change` whenever files change, debounced so a burst of
/// changes (e.g. from a single `jj` operation) collapses into one refresh
/// signal.
///
/// The returned `Debouncer` must be kept alive for the watch to keep running.
pub fn watch(
    repo_path: &Path,
    mut on_change: impl FnMut() + Send + 'static,
) -> Result<Debouncer<notify_debouncer_mini::notify::RecommendedWatcher>> {
    let mut debouncer = new_debouncer(
        DEBOUNCE,
        move |result: notify_debouncer_mini::DebounceEventResult| {
            // jj takes out lock files (e.g. working_copy.lock, git_import_export.lock)
            // on every invocation, including ours. Without filtering those out, our
            // own `jj log`/`jj status` calls would perpetually re-trigger themselves.
            if let Ok(events) = result {
                let is_real_change = events
                    .iter()
                    .any(|e| e.path.extension().is_none_or(|ext| ext != "lock"));
                if is_real_change {
                    on_change();
                }
            }
        },
    )
    .context("failed to create filesystem watcher")?;

    let watcher = debouncer.watcher();
    for entry in std::fs::read_dir(repo_path)
        .with_context(|| format!("failed to read {}", repo_path.display()))?
    {
        let entry = entry?;
        if EXCLUDED_TOP_LEVEL.contains(&entry.file_name().to_string_lossy().as_ref()) {
            continue;
        }
        watcher
            .watch(&entry.path(), RecursiveMode::Recursive)
            .with_context(|| format!("failed to watch {}", entry.path().display()))?;
    }

    Ok(debouncer)
}
