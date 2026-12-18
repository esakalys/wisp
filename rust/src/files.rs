use crate::Event;
use notify::{EventKind, RecursiveMode, Watcher, event::ModifyKind};
use std::{
    collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque},
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

fn excluded(name: &str) -> bool {
    name.starts_with('.')
        || matches!(
            name,
            "node_modules" | "target" | "target-appkit" | "DerivedData" | "__pycache__"
        )
}

// NUL cannot occur in a filename. It lets us search a whole directory in
// one pass without matching across names. Store original spelling only when
// lowercasing changed it.
#[derive(Default)]
struct Names {
    keys: String,
    originals: String,
    ends: Vec<(u32, u32)>,
}

impl Names {
    fn push(&mut self, lower: &str, name: &str) {
        self.keys.push_str(lower);
        self.keys.push('\0');
        if lower != name {
            self.originals.push_str(name);
        }
        self.ends.push((
            self.keys.len().try_into().unwrap(),
            self.originals.len().try_into().unwrap(),
        ));
    }

    fn matches<'a>(
        &'a self,
        finder: &memchr::memmem::Finder<'_>,
        mut matched: impl FnMut(&'a str, &'a str, usize),
    ) {
        let mut start = 0;
        let mut i = 0;
        while start < self.keys.len() {
            let Some(offset) = finder.find(&self.keys.as_bytes()[start..]) else {
                break;
            };
            let hit = start + offset;
            // Frequent matches are usually only a few entries apart.
            if self
                .ends
                .get(i + 8)
                .is_some_and(|&(end, _)| end as usize <= hit)
            {
                i += 9;
                i += self.ends[i..].partition_point(|&(end, _)| end as usize <= hit);
            } else {
                while self.ends[i].0 as usize <= hit {
                    i += 1;
                }
            }
            let (key_start, original_start) = if i == 0 { (0, 0) } else { self.ends[i - 1] };
            let (end, original_end) = self.ends[i];
            let lower = &self.keys[key_start as usize..end as usize - 1];
            let name = if original_start == original_end {
                lower
            } else {
                &self.originals[original_start as usize..original_end as usize]
            };
            matched(lower, name, hit - key_start as usize);
            start = end as usize;
            i += 1;
        }
    }
}

#[derive(Default)]
struct Directory {
    component: Box<str>,
    names: Names,
    children: Vec<Directory>,
}

impl Directory {
    fn lookup(&mut self, relative: &Path) -> Option<&mut Self> {
        let mut dir = self;
        for part in relative {
            let name = part.to_str()?;
            let i = dir
                .children
                .binary_search_by(|child| child.component.as_ref().cmp(name))
                .ok()?;
            dir = &mut dir.children[i];
        }
        Some(dir)
    }

    fn count(&self) -> usize {
        self.names.ends.len() + self.children.iter().map(Self::count).sum::<usize>()
    }

    fn visit<'a>(&'a self, path: &mut PathBuf, f: &mut impl FnMut(&Path, &'a Names)) {
        f(path, &self.names);
        for child in &self.children {
            path.push(&*child.component);
            child.visit(path, f);
            path.pop();
        }
    }
}

#[derive(Default)]
struct Index {
    pending: VecDeque<PathBuf>,
    root: PathBuf,
    tree: Directory,
}
impl Index {
    fn refresh(&mut self, root: &Path, dir: &Path) -> bool {
        if dir == root {
            self.root = root.into();
        }
        let Some(node) = dir
            .strip_prefix(root)
            .ok()
            .and_then(|p| self.tree.lookup(p))
        else {
            return false;
        };
        let mut entries = Names::default();
        let mut children = Vec::new();
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if excluded(&name) || (dir == root && name == "Library") {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let lower = name.to_lowercase();
            if kind.is_dir() {
                if lower.ends_with(".app") {
                    continue;
                }
                if ![
                    ".photoslibrary",
                    ".bundle",
                    ".framework",
                    ".xcodeproj",
                    ".xcassets",
                ]
                .iter()
                .any(|ext| lower.ends_with(ext))
                {
                    children.push(Box::<str>::from(name.as_str()));
                }
            } else if !kind.is_file() {
                continue;
            }
            entries.push(&lower, &name);
        }
        entries.keys.shrink_to_fit();
        entries.originals.shrink_to_fit();
        entries.ends.shrink_to_fit();
        node.names = entries;
        // Reuse unchanged subtrees. Removed subtrees drop as a unit.
        let mut old = std::mem::take(&mut node.children)
            .into_iter()
            .map(|d| (d.component.clone(), d))
            .collect::<BTreeMap<_, _>>();
        children.sort_unstable();
        node.children = children
            .into_iter()
            .map(|component| {
                old.remove(&component).unwrap_or_else(|| {
                    self.pending.push_back(dir.join(&*component));
                    Directory {
                        component,
                        ..Directory::default()
                    }
                })
            })
            .collect();
        true
    }

    fn scan_batch(&mut self, root: &Path) {
        let start = Instant::now();
        while let Some(dir) = self.pending.pop_front() {
            self.refresh(root, &dir);
            if start.elapsed() >= Duration::from_millis(12) {
                break;
            }
        }
        if self.pending.is_empty() {
            self.pending.shrink_to_fit();
        }
    }

    fn scan_all(&mut self, root: &Path) {
        self.refresh(root, root);
        while !self.pending.is_empty() {
            self.scan_batch(root);
        }
    }

    fn search(&self, query: &str) -> Vec<String> {
        if query.contains('\0') {
            return Vec::new();
        }
        let query = query.to_lowercase();
        let finder = memchr::memmem::Finder::new(&query);
        type Rank<'a> = (u8, usize, usize, usize, &'a str, usize);
        let mut best: BinaryHeap<(Rank, PathBuf)> = BinaryHeap::with_capacity(31);
        // Sorted depth-first traversal preserves Path ordering for tied names.
        let mut ordinal = 0usize;
        self.tree
            .visit(&mut self.root.clone(), &mut |dir, entries| {
                ordinal += 1;
                entries.matches(&finder, |lower, name, at| {
                    let tier = if lower == query {
                        0
                    } else if at == 0 && lower[query.len()..].starts_with('.') {
                        1
                    } else if at == 0 {
                        2
                    } else if !lower.as_bytes()[at - 1].is_ascii_alphanumeric() {
                        3
                    } else {
                        4
                    };
                    let key = (tier, at, name.len(), dir.as_os_str().len(), name, ordinal);
                    if best.len() < 30 || best.peek().is_some_and(|last| key < last.0) {
                        best.push((key, dir.join(name)));
                        if best.len() > 30 {
                            best.pop();
                        }
                    }
                });
            });
        best.into_sorted_vec()
            .into_iter()
            .map(|(_, path)| path.to_string_lossy().into_owned())
            .collect()
    }
}

enum Work {
    Query(Option<(u64, String)>),
    Changed(PathBuf),
    Rescan,
    Continue,
    Stop,
}
pub struct Service(mpsc::Sender<Work>);
impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.send(Work::Stop);
    }
}
impl Service {
    pub fn query(&self, query: Option<(u64, &str)>) -> bool {
        self.0
            .send(Work::Query(query.map(|(id, q)| (id, q.into()))))
            .is_ok()
    }
    pub fn start(root: PathBuf, output: async_channel::Sender<Event>) -> Self {
        let (tx, rx) = mpsc::channel();
        let changes = tx.clone();
        std::thread::spawn(move || {
            let watch_root = root.clone();
            let watcher =
                notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
                    let Ok(ev) = result else {
                        let _ = changes.send(Work::Rescan);
                        return;
                    };
                    if ev.need_rescan() {
                        let _ = changes.send(Work::Rescan);
                        return;
                    }
                    if matches!(
                        ev.kind,
                        EventKind::Access(_)
                            | EventKind::Modify(ModifyKind::Data(_) | ModifyKind::Metadata(_))
                    ) {
                        return;
                    }
                    for path in ev.paths {
                        let Ok(relative) = path.strip_prefix(&watch_root) else {
                            continue;
                        };
                        if relative.starts_with("Library")
                            || relative.iter().any(|s| excluded(&s.to_string_lossy()))
                        {
                            continue;
                        }
                        if let Some(parent) = path.parent() {
                            let _ = changes.send(Work::Changed(parent.into()));
                        }
                    }
                })
                .and_then(|mut w| {
                    w.watch(&root, RecursiveMode::Recursive)?;
                    Ok(w)
                });
            if let Err(e) = &watcher {
                eprintln!("File watcher unavailable, using periodic scans: {e}");
            }
            let mut index = Index::default();
            let mut current = None;
            let mut next = Work::Rescan;
            let mut started = None;
            let mut last_search = Instant::now();
            let mut previous = None;
            loop {
                let mut dirty = BTreeSet::new();
                let mut rescan = false;
                let mut update = false;
                for work in std::iter::once(next).chain(rx.try_iter().take(4096)) {
                    match work {
                        Work::Stop => return,
                        Work::Continue => (),
                        Work::Rescan => rescan = true,
                        Work::Changed(dir) => {
                            dirty.insert(dir);
                        }
                        Work::Query(q) => {
                            current = q;
                            previous = None;
                            update = true;
                        }
                    }
                }
                if rescan {
                    started = Some(Instant::now());
                    index = Index::default();
                    index.refresh(&root, &root);
                    update = true;
                } else {
                    for dir in dirty {
                        update |= index.refresh(&root, &dir);
                    }
                }
                if !index.pending.is_empty() {
                    index.scan_batch(&root);
                    update |= index.pending.is_empty()
                        || last_search.elapsed() >= Duration::from_millis(120);
                }
                if index.pending.is_empty()
                    && let Some(start) = started.take()
                {
                    eprintln!(
                        "File index: {} entries in {:?}",
                        index.count(),
                        start.elapsed()
                    );
                }
                if update && let Some((id, q)) = &current {
                    let hits = index.search(q);
                    last_search = Instant::now();
                    if previous.as_ref() != Some(&hits) {
                        previous = Some(hits.clone());
                        let _ = output.try_send(Event::Files(*id, hits));
                    }
                }
                next = if !index.pending.is_empty() {
                    Work::Continue
                } else if watcher.is_ok() {
                    let Ok(work) = rx.recv() else { return };
                    work
                } else {
                    rx.recv_timeout(Duration::from_secs(60))
                        .unwrap_or(Work::Rescan)
                };
            }
        });
        Self(tx)
    }
}
impl Index {
    fn count(&self) -> usize {
        self.tree.count()
    }
}
pub fn benchmark(root: &Path) {
    let start = Instant::now();
    let mut index = Index::default();
    index.scan_all(root);
    println!("{} entries in {:?}", index.count(), start.elapsed());
    for q in ["ve", "velin", "test", "wisp", "screenshot", "re"] {
        let mut times = Vec::new();
        for _ in 0..31 {
            let start = Instant::now();
            std::hint::black_box(index.search(q));
            times.push(start.elapsed());
        }
        times.sort();
        println!(
            "{q}: {} hits, median {:?}, p95 {:?}",
            index.search(q).len(),
            times[15],
            times[29]
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Temp(PathBuf);
    impl Temp {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir()
                .canonicalize()
                .unwrap()
                .join(format!("wisp-{tag}-{}", std::process::id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn ranking_limit_and_exclusions() {
        let tmp = Temp::new("ranking");
        let root = &tmp.0;
        for dir in [
            "Library",
            "node_modules",
            ".git",
            "target",
            "Demo.app",
            "docs",
        ] {
            fs::create_dir(root.join(dir)).unwrap();
            fs::write(root.join(dir).join("Invoice.pdf"), "").unwrap();
        }
        std::os::unix::fs::symlink(root, root.join("loop")).unwrap();
        for i in 0..50 {
            fs::write(root.join(format!("old-invoice-{i}")), "").unwrap();
        }
        fs::write(root.join("invoice"), "").unwrap();
        let mut index = Index::default();
        index.scan_all(root);
        let hits = index.search("INVOICE");
        assert_eq!(hits.len(), 30);
        assert_eq!(hits[0], root.join("invoice").to_str().unwrap());
        assert_eq!(hits[1], root.join("docs/Invoice.pdf").to_str().unwrap());
        assert_eq!(index.search("pdf").len(), 1);
    }

    #[test]
    fn packed_names_preserve_boundaries_case_and_path_order() {
        let tmp = Temp::new("compact");
        let root = &tmp.0;
        for dir in ["a0", "a", "a/z", "b/z"] {
            fs::create_dir_all(root.join(dir)).unwrap();
            fs::write(root.join(dir).join("İstanbul.TXT"), "").unwrap();
        }
        let mut index = Index::default();
        index.scan_all(root);
        let expected = ["a", "a0", "a/z", "b/z"]
            .map(|d| root.join(d).join("İstanbul.TXT").display().to_string());
        assert_eq!(index.search("i\u{307}STANBUL"), expected);
        let mut names = Names::default();
        for _ in 0..50 {
            names.push("ab", "ab");
        }
        assert!(names.originals.is_empty());
        names.push("baba", "Baba");
        names.matches(&memchr::memmem::Finder::new("bb"), |_, _, _| {
            panic!("crossed boundary")
        });
        let mut hits = vec![];
        names.matches(&memchr::memmem::Finder::new("ba"), |_, name, at| {
            hits.push((name, at))
        });
        assert_eq!(hits, [("Baba", 0)]);
    }

    #[test]
    fn live_changes() {
        let tmp = Temp::new("watch");
        let root = &tmp.0;
        let (tx, rx) = async_channel::unbounded();
        let service = Service::start(root.clone(), tx);
        assert!(service.query(Some((42, "needle"))));
        let wait = |expected: Vec<String>| {
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(5) {
                if let Ok(Event::Files(42, hits)) = rx.try_recv()
                    && hits == expected
                {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            panic!("missing update for {expected:?}");
        };
        wait(vec![]);
        fs::create_dir(root.join("old")).unwrap();
        fs::write(root.join("old/needle"), "").unwrap();
        wait(vec![root.join("old/needle").display().to_string()]);
        fs::rename(root.join("old"), root.join("new")).unwrap();
        wait(vec![root.join("new/needle").display().to_string()]);
        fs::remove_dir_all(root.join("new")).unwrap();
        wait(vec![]);
    }
}
