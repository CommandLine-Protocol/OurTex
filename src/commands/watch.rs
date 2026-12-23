use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, SystemTime};

use super::{compile_and_report, notice, open, WatchArgs};
use crate::error::Result;
use crate::{compiler, ui, util};

const WATCHED_EXTENSIONS: &[&str] = &[
    "tex", "bib", "sty", "cls", "bst", "cfg", "def", "png", "jpg", "jpeg", "gif", "pdf", "eps",
    "svg", "tikz", "csv", "dat",
];
const MAX_DEPTH: usize = 6;

type Snapshot = BTreeMap<PathBuf, (SystemTime, u64)>;

fn snapshot(root: &Path, skip_pdf: &Path, skip_dir: Option<&Path>) -> Snapshot {
    let mut map = Snapshot::new();
    walk(root, skip_pdf, skip_dir, 0, &mut map);
    map
}

fn walk(dir: &Path, skip_pdf: &Path, skip_dir: Option<&Path>, depth: usize, map: &mut Snapshot) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if name.starts_with('.')
                || name == "build"
                || name == "target"
                || name == "node_modules"
            {
                continue;
            }
            if let (Some(skip), Ok(canon)) = (skip_dir, path.canonicalize()) {
                if canon == skip {
                    continue;
                }
            }
            walk(&path, skip_pdf, skip_dir, depth + 1, map);
        } else if kind.is_file() {
            let watched = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| WATCHED_EXTENSIONS.contains(&e.to_lowercase().as_str()))
                .unwrap_or(false);
            if !watched || path == skip_pdf {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    map.insert(path, (modified, meta.len()));
                }
            }
        }
    }
}

pub fn run(args: WatchArgs) -> Result<()> {
    let input = compiler::resolve_input(&args.common.file)?;
    let root = util::parent_or_dot(&input);
    let pdf = compiler::pdf_path(&input, args.common.output_dir.as_deref());
    let skip_dir = args
        .common
        .output_dir
        .as_deref()
        .and_then(|d| d.canonicalize().ok());

    ui::info(format!(
        "Watching {} for changes. Press Ctrl+C to stop.",
        root.display()
    ));
    if let Some(notice) = notice::start() {
        notice.show();
    }

    let mut common = args.common.clone();
    common.file = input;
    let mut opened = false;

    let build = |opened: &mut bool| match compile_and_report(&common) {
        Ok(outcome) => {
            if args.open && !*opened {
                *opened = true;
                if let Err(e) = open::open_pdf(&outcome.pdf) {
                    ui::error(e.message);
                }
            }
        }
        Err(e) => {
            ui::error(&e.message);
            if let Some(h) = &e.hint {
                ui::hint(h);
            }
            ui::info("Waiting for changes...");
        }
    };

    build(&mut opened);
    let mut known = snapshot(&root, &pdf, skip_dir.as_deref());

    loop {
        sleep(Duration::from_millis(500));
        let now = snapshot(&root, &pdf, skip_dir.as_deref());
        if now != known {
            sleep(Duration::from_millis(300)); // let editors finish writing
            ui::info("\nChange detected.");
            build(&mut opened);
            known = snapshot(&root, &pdf, skip_dir.as_deref());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_ignores_build_dir() {
        let root = std::env::temp_dir().join(format!("ourtex-watch-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let build = root.join("build");
        fs::create_dir_all(&build).unwrap();
        let tex = root.join("main.tex");
        let built_pdf = build.join("main.pdf");
        let built_tex = build.join("generated.tex");
        fs::write(&tex, "hi").unwrap();
        fs::write(&built_pdf, "pdf").unwrap();
        fs::write(&built_tex, "tex").unwrap();

        let snap = snapshot(&root, &root.join("main.pdf"), None);
        assert!(snap.contains_key(&tex));
        assert!(!snap.contains_key(&built_pdf));
        assert!(!snap.contains_key(&built_tex));

        let _ = fs::remove_dir_all(&root);
    }
}
