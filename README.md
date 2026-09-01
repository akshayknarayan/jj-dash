# jj-dash

A terminal dashboard for the [Jujutsu (`jj`)](https://github.com/jj-vcs/jj) VCS. It shows `jj log` and `jj status` side by side and keeps them live: any change to the repository (a `jj` command, an edit to a tracked file) refreshes the view automatically, no manual re-run required.

## Install / run

Requires a Rust toolchain and `jj` on `PATH`.

```sh
cargo run --release -- [path]
```

`path` defaults to the current directory and can point anywhere inside a `jj` repo (or its subdirectories).

## Usage

```
┌ jj log ──────────────────────┐
│ @  ...                       │
│ │  ...                       │
│ ◆  root()                    │
└───────────────────────────────┘
┌ jj status ───────────────────┐
│ Working copy changes: ...     │
└───────────────────────────────┘
 q quit | Tab switch pane | j/k scroll | r refresh
```

| Key                    | Action                          |
| ---------------------- | -------------------------------- |
| `q`, `Esc`, `Ctrl-C`    | Quit                              |
| `Tab`                   | Switch focus between panes        |
| `j` / `k`, `↓` / `↑`    | Scroll focused pane by one line   |
| `d` / `u`, `PageDown/Up`| Scroll focused pane by 15 lines   |
| `r`                     | Force an immediate refresh        |

## How it works

- `jj log`/`jj status` are run with `--color=always` and their ANSI output is parsed straight into ratatui `Text` (via `ansi-to-tui`), so jj's own graph and coloring render as-is.
- A recursive filesystem watch (`notify` + `notify-debouncer-mini`) on the repo root triggers a refresh on any change, debounced 300ms. Top-level entries excluded by `.gitignore` are never watched, both to avoid unneeded refreshes and because those are exactly the directories (build output, `node_modules`, caches, ...) most likely to be huge or permission-restricted.
- jj itself takes out lock files under `.jj/` on every invocation, including the dashboard's own `jj log`/`jj status` calls — left unchecked, that's a self-triggering refresh loop. `.lock` file events are filtered out, and refreshes are additionally throttled to at most once per 500ms as a backstop.
