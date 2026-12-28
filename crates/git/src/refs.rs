//! Finds a repository and turns names like `HEAD`, `v1.2`, `main~3` or `ab12cd3` into commits.

use crate::store::{Reader, Store};
use crate::{damaged, io, Commit, Error, Kind, Oid, OidKind, Result};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub struct Repo {
    /// The folder `.git` of this working copy.
    pub git: PathBuf,
    /// The folder `.git` that all working copies share.
    pub common: PathBuf,
    pub kind: OidKind,
    partial: bool,
    store: OnceLock<Store>,
    /// Commits whose parents were left on the server ("shallow clone").
    pub shallow: HashSet<Oid>,
    /// Objects that git shows in place of others (`refs/replace`). This reader shows the originals.
    pub replaced: usize,
    /// The old way to do the same, a file with other parents. It is not followed either.
    pub grafts: bool,
}

impl Repo {
    /// Looks in this folder and then in all folders above it.
    pub fn discover(from: &Path) -> Result<Repo> {
        let from = std::fs::canonicalize(from).map_err(io(from))?;
        for dir in from.ancestors() {
            if let Some(git) = git_folder(dir)? {
                return Repo::open(git);
            }
        }
        Err(Error::NotFound(format!("no git repository in {} or above it", from.display())))
    }
    fn open(git: PathBuf) -> Result<Repo> {
        let common = match std::fs::read_to_string(git.join("commondir")) {
            Ok(s) => {
                let p = git.join(s.trim());
                std::fs::canonicalize(&p).map_err(io(&p))?
            }
            Err(_) => git.clone(),
        };
        let config = std::fs::read(common.join("config")).unwrap_or_default();
        let config = String::from_utf8_lossy(&config).into_owned();
        let kind = match setting(&config, "extensions", "objectformat").as_deref() {
            None | Some("sha1") => OidKind::Sha1,
            Some("sha256") => OidKind::Sha256,
            Some(x) => return Err(Error::Unsupported(format!("object names made with {x}"))),
        };
        if setting(&config, "extensions", "refstorage").is_some_and(|s| s != "files") {
            return Err(Error::Unsupported("this repository keeps its branches in a reftable".into()));
        }
        let partial = setting(&config, "extensions", "partialclone").is_some();
        let list = std::fs::read_to_string(common.join("shallow")).unwrap_or_default();
        let shallow = list.lines().filter_map(|l| Oid::from_hex(l.trim(), kind)).collect();
        let mut repo = Repo { git, common, kind, partial, store: OnceLock::new(), shallow, replaced: 0, grafts: false };
        repo.replaced = repo.refs().iter().filter(|r| r.0.starts_with("refs/replace/")).count();
        repo.grafts = std::fs::metadata(repo.common.join("info/grafts")).is_ok_and(|m| m.len() > 0);
        Ok(repo)
    }
    /// The objects. Opened at the first question for them, because the tables of a large project are large.
    pub fn store(&self) -> Result<&Store> {
        if let Some(s) = self.store.get() {
            return Ok(s);
        }
        let mut s = Store::open(&self.common.join("objects"), self.kind)?;
        s.partial |= self.partial;
        Ok(self.store.get_or_init(|| s))
    }
    pub fn reader(&self, memory: usize) -> Result<Reader<'_>> {
        Ok(Reader::new(self.store()?, memory))
    }
    /// The branch that HEAD stands on, for example `main`.
    pub fn branch(&self) -> Option<String> {
        let head = std::fs::read_to_string(self.git.join("HEAD")).ok()?;
        head.trim().strip_prefix("ref: refs/heads/").map(str::to_string)
    }
    /// All names of branches, tags and so on with their objects. Names of single files win over packed ones.
    pub fn refs(&self) -> Vec<(String, Oid)> {
        let mut all: std::collections::BTreeMap<String, Oid> = Default::default();
        for line in std::fs::read_to_string(self.common.join("packed-refs")).unwrap_or_default().lines() {
            if let Some((id, name)) = line.split_once(' ') {
                if let Some(id) = Oid::from_hex(id, self.kind) {
                    all.insert(name.to_string(), id);
                }
            }
        }
        let mut names = vec![];
        list(&self.common.join("refs"), "refs", 0, &mut names);
        for name in names {
            if let Some(id) = self.single(&name, 0) {
                all.insert(name, id);
            }
        }
        all.into_iter().collect()
    }
    fn single(&self, name: &str, depth: usize) -> Option<Oid> {
        if depth > 5 || name.split('/').any(|p| p == ".." || p.is_empty()) || name.contains('\\') {
            return None;
        }
        for dir in [&self.git, &self.common] {
            if let Ok(s) = std::fs::read_to_string(dir.join(name)) {
                return match s.trim().strip_prefix("ref: ") {
                    Some(next) => self.name(next.trim(), depth + 1),
                    None => Oid::from_hex(s.trim(), self.kind),
                };
            }
        }
        None
    }
    fn name(&self, name: &str, depth: usize) -> Option<Oid> {
        self.single(name, depth).or_else(|| {
            let text = std::fs::read_to_string(self.common.join("packed-refs")).ok()?;
            let line = text.lines().find(|l| l.split_once(' ').is_some_and(|x| x.1 == name))?;
            Oid::from_hex(line.split_once(' ')?.0, self.kind)
        })
    }
    /// The commit behind a name. Knows `~3`, `^`, `^2`, tags, branches, remote branches and short object names.
    pub fn resolve(&self, what: &str) -> Result<Oid> {
        let not_found = || Error::NotFound(format!("no branch, tag or commit named '{what}'"));
        let end = what.find(['~', '^']).unwrap_or(what.len());
        let (name, mut steps) = what.split_at(end);
        let name = if name.is_empty() || name == "@" { "HEAD" } else { name };
        // The branch we are on, without steps: no object has to be opened.
        if steps.is_empty() && name == "HEAD" && self.branch().is_some() {
            return self.name("HEAD", 0).ok_or(Error::NotFound("this repository has no commit yet".into()));
        }
        let store = self.store()?;
        let full = Oid::from_hex(name, self.kind).filter(|id| store.find(id).is_some());
        let named = || {
            ["", "refs/", "refs/tags/", "refs/heads/", "refs/remotes/"]
                .iter()
                .find_map(|p| self.name(&format!("{p}{name}"), 0))
                .or_else(|| self.name(&format!("refs/remotes/{name}/HEAD"), 0))
        };
        let mut r = self.reader(1 << 20)?;
        let mut id = match full.or_else(named) {
            Some(id) => id,
            None => {
                let mut near = store.starting_with(&name.to_ascii_lowercase());
                near.retain(|id| r.by_name(id).is_ok_and(|x| matches!(x.0, Kind::Commit | Kind::Tag)));
                match near[..] {
                    [one] => one,
                    [] if name == "HEAD" => return Err(Error::NotFound("this repository has no commit yet".into())),
                    [] => return Err(not_found()),
                    _ => return Err(Error::NotFound(format!("more than one object starts with '{name}'"))),
                }
            }
        };
        id = self.peel(&mut r, id)?;
        while !steps.is_empty() {
            let digits = steps[1..].find(|c: char| !c.is_ascii_digit()).map_or(steps.len(), |n| n + 1);
            let n: usize = if digits == 1 { 1 } else { steps[1..digits].parse().map_err(|_| not_found())? };
            if steps.starts_with('~') {
                for _ in 0..n {
                    id = *self.commit(&mut r, &id)?.parents.first().ok_or_else(not_found)?;
                }
            } else if steps.starts_with('^') {
                if n > 0 {
                    id = *self.commit(&mut r, &id)?.parents.get(n - 1).ok_or_else(not_found)?;
                }
            } else {
                return Err(not_found());
            }
            steps = &steps[digits..];
        }
        Ok(id)
    }
    /// A commit as this copy of the repository knows it: at the border of a shallow copy it has no parents.
    pub fn commit(&self, r: &mut Reader, id: &Oid) -> Result<Commit> {
        let mut c = r.commit(id)?;
        if self.shallow.contains(id) {
            c.parents.clear();
        }
        Ok(c)
    }
    /// The commit that a tag names, or the commit itself.
    pub fn peel(&self, r: &mut Reader, mut id: Oid) -> Result<Oid> {
        for _ in 0..10 {
            let (kind, data) = r.by_name(&id)?;
            match kind {
                Kind::Commit => return Ok(id),
                Kind::Tag => {
                    let next = data.split(|&b| b == b'\n').next().and_then(|l| l.strip_prefix(b"object "));
                    let next = next.and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| Oid::from_hex(h, self.kind));
                    id = next.ok_or(Error::Damaged(format!("the tag {} names no object", id.short())))?;
                }
                k => return Err(Error::NotFound(format!("{} is a {}, not a commit", id.short(), k.name()))),
            }
        }
        damaged("tags that name each other")
    }
}

/// `dir/.git` as a folder, or as a file that says where the folder is, or `dir` itself when it is a bare repository.
fn git_folder(dir: &Path) -> Result<Option<PathBuf>> {
    let dot = dir.join(".git");
    if dot.is_dir() {
        return Ok(looks_right(&dot).then_some(dot));
    }
    if dot.is_file() {
        let text = std::fs::read_to_string(&dot).map_err(io(&dot))?;
        let Some(p) = text.trim().strip_prefix("gitdir:") else {
            return damaged(format!("{} does not say where the repository is", dot.display()));
        };
        let p = dir.join(p.trim());
        return std::fs::canonicalize(&p).map(Some).map_err(io(&p));
    }
    Ok(looks_right(dir).then(|| dir.to_path_buf()))
}
fn looks_right(dir: &Path) -> bool {
    dir.join("HEAD").is_file() && (dir.join("objects").is_dir() || dir.join("commondir").is_file())
}
fn list(dir: &Path, name: &str, depth: usize, out: &mut Vec<String>) {
    if depth > 20 {
        return;
    }
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Some(n) = e.file_name().to_str().map(|n| format!("{name}/{n}")) else { continue };
        match e.file_type() {
            Ok(t) if t.is_dir() => list(&e.path(), &n, depth + 1, out),
            Ok(_) => out.push(n),
            Err(_) => {}
        }
    }
}
/// One value of git's config file. Enough for the few words that change how files must be read.
fn setting(config: &str, section: &str, key: &str) -> Option<String> {
    let mut inside = false;
    let mut found = None;
    for line in config.lines().map(str::trim) {
        if let Some(head) = line.strip_prefix('[') {
            inside = head.trim_end_matches(']').trim().eq_ignore_ascii_case(section);
        } else if inside {
            let (k, v) = line.split_once('=').unwrap_or((line, "true"));
            if k.trim().eq_ignore_ascii_case(key) {
                found = Some(v.trim().trim_matches('"').to_ascii_lowercase());
            }
        }
    }
    found
}
