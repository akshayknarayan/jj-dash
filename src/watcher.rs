use anyhow::{Context, Result};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use notify_debouncer_mini::notify::RecursiveMode;
use notify_debouncer_mini::{new_debouncer, Debouncer};
use std::path::Path;
use std::time::Duration;

const DEBOUNCE: Duration = Duration::from_millis(300);

// Never watched, regardless of .gitignore: neither is jj-relevant repo
// state, and .git in particular can be enormous.
const HARD_EXCLUDED_TOP_LEVEL: &[&str] = &[".git", ".claude"];

// Always watched, regardless of .gitignore: this is where `jj` itself
// lives. Colocated repos often list it in .gitignore (or .git/info/exclude)
// so git leaves it alone, which has no bearing on whether jj-dash should.
const ALWAYS_WATCHED_TOP_LEVEL: &str = ".jj";

/// Watches `repo_path` recursively -- skipping [`HARD_EXCLUDED_TOP_LEVEL`]
/// entries and anything `repo_path`'s `.gitignore` excludes -- and invokes
/// `on_change` whenever files change, debounced so a burst of changes (e.g.
/// from a single `jj` operation) collapses into one refresh signal.
///
/// Gitignored entries are skipped before we ever try to watch them, not
/// merely filtered out of the refresh signal afterward: they're exactly the
/// directories most likely to be huge, permission-restricted, or otherwise
/// unwatchable (build output, `node_modules`, caches, ...), and a single
/// failed `watch()` call would otherwise take down the whole dashboard.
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

    let gitignore = load_gitignore(repo_path);

    let watcher = debouncer.watcher();
    for entry in std::fs::read_dir(repo_path)
        .with_context(|| format!("failed to read {}", repo_path.display()))?
    {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if HARD_EXCLUDED_TOP_LEVEL.contains(&name.as_ref()) {
            continue;
        }
        if name != ALWAYS_WATCHED_TOP_LEVEL {
            let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
            if gitignore.matched(entry.path(), is_dir).is_ignore() {
                continue;
            }
        }
        watcher
            .watch(&entry.path(), RecursiveMode::Recursive)
            .with_context(|| format!("failed to watch {}", entry.path().display()))?;
    }

    Ok(debouncer)
}

/// Builds a matcher for `repo_path`'s top-level `.gitignore`. A repo with no
/// `.gitignore` (or one that fails to parse) just matches nothing -- there's
/// nothing wrong with running jj-dash in a repo that doesn't have one.
fn load_gitignore(repo_path: &Path) -> Gitignore {
    let mut builder = GitignoreBuilder::new(repo_path);
    builder.add(repo_path.join(".gitignore"));
    builder.build().unwrap_or_else(|_| Gitignore::empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    struct TempRepo {
        path: std::path::PathBuf,
    }

    impl TempRepo {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("jj-dash-test-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TempRepo {
        fn drop(&mut self) {
            // A 0o000 subdirectory can't be removed until its permissions are restored.
            fn restore_perms(dir: &Path) {
                if let Ok(entries) = fs::read_dir(dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o755));
                        if entry.file_type().is_ok_and(|t| t.is_dir()) {
                            restore_perms(&path);
                        }
                    }
                }
            }
            restore_perms(&self.path);
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    // A directory that's both gitignored and unreadable is a realistic
    // combination (e.g. a root-owned cache or build artifact) and, before
    // gitignored entries were skipped, made `watch()` fail outright for the
    // whole repo instead of just leaving that one directory unwatched.
    #[test]
    fn skips_gitignored_permission_denied_dir() {
        let repo = TempRepo::new("permdenied");
        fs::write(repo.path.join(".gitignore"), "unreadable/\n").unwrap();
        let blocked = repo.path.join("unreadable");
        fs::create_dir(&blocked).unwrap();
        fs::set_permissions(&blocked, fs::Permissions::from_mode(0o000)).unwrap();

        watch(&repo.path, || {}).expect("gitignored, unreadable dir should be skipped, not fatal");
    }

    #[test]
    fn still_watches_jj_dir_even_if_gitignored() {
        let repo = TempRepo::new("jjdir");
        fs::write(repo.path.join(".gitignore"), ".jj/\n").unwrap();
        fs::create_dir(repo.path.join(".jj")).unwrap();

        watch(&repo.path, || {}).expect(".jj should always be watched");
    }
}
