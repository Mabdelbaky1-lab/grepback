//! Each promise of the first page, attacked: it only reads, nothing leaves the computer, no people, no keys.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const KEY: &str = "q7ZpL2mX9vRt4KsW8nYb";
const PASSWORD: &str = "correcthorse";

fn git(dir: &Path, a: &[&str]) {
    let o = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=Sara Example", "-c", "user.email=sara@example.com", "-c", "commit.gpgsign=false"])
        // No tidying up in the background: it would change files while a test compares them. Long names also on Windows.
        .args([
            "-c",
            "gc.auto=0",
            "-c",
            "maintenance.auto=false",
            "-c",
            "core.longpaths=true",
            "-c",
            "core.autocrlf=false",
        ])
        .args(a)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}
fn grepback(dir: &Path, a: &[&str]) -> (Option<i32>, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_grepback")).arg("-C").arg(dir).args(a).output().unwrap();
    (o.status.code(), String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).into_owned())
}
fn files(dir: &Path, out: &mut BTreeMap<PathBuf, (Vec<u8>, std::time::SystemTime)>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            if !p.ends_with(".git/grepback") {
                files(&p, out);
            }
        } else {
            out.insert(p.clone(), (std::fs::read(&p).unwrap(), e.metadata().unwrap().modified().unwrap()));
        }
    }
}
fn repo(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    let write = |s: &str| std::fs::write(dir.join("a.py"), s).unwrap();
    write(&format!("token = '{KEY}'\npassword = \"{PASSWORD}\"\nold_name()\nold_name()\nold_name()\n"));
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", &format!("Start with {KEY}")]);
    for n in (0..3).rev() {
        write(&("old_name()\n".repeat(n) + "new_name()\n"));
        git(&dir, &["commit", "-qam", "Take one away, says Sara Example\n\nAsk sara@example.com\n\nSigned-off-by: Sara Example <sara@example.com>"]);
    }
    dir
}

#[test]
fn only_reads_and_tells_no_secrets() {
    let dir = repo("promises");
    let mut before = BTreeMap::new();
    files(&dir, &mut before);
    let page = dir.with_extension("html");
    let list: [&[&str]; 17] = [
        &["old_name", "new_name"],
        &["old_name", "--json"],
        &["old_name", "--why", "--json"],
        &["token", "--why", "--json"],
        &["token", "--why"],
        &["password", "--came"],
        &[KEY, "--why", "--json"],
        &[KEY, "--why"],
        &[KEY],
        &["token", "--commits", "--json"],
        &["--new", "9y", "--all"],
        &["--new", "9y", "--all", "--json"],
        &["old_name", "--to", "new_name", "--json"],
        &["old_name", "--to", "new_name"],
        &["old_name", "--base", "HEAD~2", "--json"],
        &["--left-out"],
        &["--page", page.to_str().unwrap()],
    ];
    for a in list {
        let (code, text) = grepback(&dir, a);
        assert_eq!(code, Some(0), "{a:?}: {text}");
        assert!(!text.contains(KEY), "{a:?} shows a key:\n{text}");
        // As a word the password is a normal word; next to its name it is hidden.
        if a.contains(&"--why") || a.contains(&"--came") {
            assert!(!text.contains(PASSWORD), "{a:?} shows a password:\n{text}");
        }
        if a.contains(&"--json") {
            // No answer has a field for the author. What somebody wrote into a message is shown as it stands.
            assert!(!text.contains("author") && !text.contains("\"name\""), "{a:?} has a field for a person");
            let title = "Take one away, says Sara Example";
            let titles = text.matches(title).count();
            assert_eq!(titles, text.matches("Sara").count(), "{a:?} shows a name that stands in no message");
            assert!(!a.contains(&"--why") || a[0] != "old_name" || titles > 0, "the message is shown whole");
            let text = text.replace(title, "");
            assert!(!text.contains("Sara") && !text.contains("example.com"), "{a:?} names a person");
            assert!(!text.contains("Signed-off-by"), "{a:?} shows who signed");
        }
        assert!(!text.contains("example.com"), "{a:?} shows an address");
    }
    // The curves know the key; the page must not.
    let l = grepback_core::list::List::open(&dir, &Default::default(), &Default::default()).unwrap();
    assert_eq!(l.word(KEY).unwrap(), [(0, 1), (1, -1)]);
    let o = grepback_core::page::Options {
        name: "x".into(),
        url: None,
        link: None,
        start: vec![KEY.into()],
        tales: vec![],
        public: false,
        licence: None,
        most: 1 << 20,
        least: 1,
    };
    let data = grepback_core::page::make(&l, &o, &Default::default()).unwrap();
    let (head_text, all) = opened(&data);
    assert!(head_text.contains("\"hidden_keys\":1") && !head_text.contains(KEY));
    assert!(all.contains("old_name") && all.contains("Take one away, says [name]"), "{all}");
    assert!(!all.contains(KEY) && !all.contains("Sara") && !all.contains("example.com"));

    let mut after = BTreeMap::new();
    files(&dir, &mut after);
    assert!(before == after, "a file of the repository was changed");
    assert_eq!(grepback(&dir, &["new_name", "--base", "HEAD~3"]).0, Some(1));
    assert_eq!(grepback(&dir, &["old_name", "--at-most", "0"]).0, Some(0));
    assert_eq!(grepback(&dir, &["neverThere"]).0, Some(1));
    // A page never lands on a file that is no page.
    let source = dir.join("a.py");
    assert_eq!(grepback(&dir, &["--page", source.to_str().unwrap()]).0, Some(2));
    assert!(std::fs::read_to_string(&source).unwrap().contains("new_name"));
    let foreign = dir.with_extension("mine.html");
    std::fs::write(&foreign, "<h1>my own page</h1>").unwrap();
    assert_eq!(grepback(&dir, &["--page", foreign.to_str().unwrap()]).0, Some(2));
    assert_eq!(std::fs::read_to_string(&foreign).unwrap(), "<h1>my own page</h1>");
    std::fs::remove_file(&foreign).unwrap();
    // A page of its own is made again.
    assert_eq!(grepback(&dir, &["--page", page.to_str().unwrap()]).0, Some(0));
    grepback(&dir, &["--forget"]);
    assert!(!dir.join(".git/grepback").exists());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(page);
}

/// Nothing leaves this computer: no line of the program can open a connection or start another program,
/// files are written only by the list and by `page`, and there is no foreign library that could do it.
#[test]
fn has_no_way_out() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for name in ["git", "core", "cli"] {
        let part = root.join(name);
        for e in std::fs::read_dir(part.join("src")).unwrap().flatten() {
            let text = std::fs::read_to_string(e.path()).unwrap();
            // The tests stand at the end of a file and are not in the program. They make folders to be tried in.
            let text = text.split("\n#[cfg(test)]\n").next().unwrap();
            let file = format!("{name}/{}", e.file_name().to_string_lossy());
            for word in
                ["std::net", "net::", "Command", "process::Child", "extern \"", "unsafe {", "TcpStream", "UnixStream"]
            {
                assert!(!text.contains(word), "{file} uses {word}");
            }
            let may_write = ["core/list.rs", "core/index.rs", "core/page.rs", "cli/main.rs"].contains(&file.as_str());
            for word in ["OpenOptions", "remove_file", "remove_dir", "rename(", "new_file(", "create_dir"] {
                assert!(may_write || !text.contains(word), "{file} uses {word}");
            }
            // These two follow links and write over what is there. There is one way to make a file: `index::new_file`.
            for word in ["File::create(", "fs::write(", "remove_dir_all", "create(true)"] {
                assert!(!text.contains(word), "{file} uses {word}");
            }
        }
        let cargo = std::fs::read_to_string(part.join("Cargo.toml")).unwrap();
        let needs = cargo.split("[dependencies]").nth(1).unwrap_or("").split('[').next().unwrap().to_string();
        assert!(needs.lines().filter(|l| l.contains('=')).all(|l| l.starts_with("grepback-")), "{needs}");
    }
}

/// Two more projects for the attacks below.
fn small(name: &str, text: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("a"), text).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "one"]);
    dir
}

/// A stranger's project holds a repository as a plain folder, with links in it that lead to a file of the user.
/// Old names could be guessed; now the folder is not used at all, and no link is ever followed.
#[cfg(unix)]
#[test]
fn never_writes_through_a_link() {
    use std::os::unix::fs::symlink;
    let dir = small("evil", "x");
    let home = dir.with_extension("home");
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("other")).unwrap();
    let precious = home.join("zshrc");
    std::fs::write(&precious, "precious").unwrap();
    let run = |at: &Path, a: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_grepback"));
        c.arg("-C").arg(at).args(a).env("HOME", &home).env_remove("XDG_CACHE_HOME");
        let o = c.output().unwrap();
        (o.status.code(), String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).into_owned())
    };
    // 1. The folder inside another project.
    let inner = small("evil-inner", "hello");
    git(&dir, &["clone", "-q", "--bare", inner.to_str().unwrap(), "docs"]);
    let docs = dir.join("docs");
    std::fs::create_dir(docs.join("grepback")).unwrap();
    for n in 0..200 {
        symlink(&precious, docs.join(format!("grepback/try-{n}"))).unwrap();
    }
    symlink(&precious, docs.join("grepback/branches")).unwrap();
    let (code, text) = run(&docs, &["hello"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(std::fs::read_dir(docs.join("grepback")).unwrap().count(), 201, "nothing was written there");
    assert!(run(&docs, &["--list"]).1.contains(".cache/grepback"));
    // 2. `.git/grepback` itself is a link to another folder.
    std::fs::write(home.join("other/notes.words"), "mine").unwrap();
    std::fs::write(home.join("other/branches"), "mine").unwrap();
    symlink(home.join("other"), inner.join(".git/grepback")).unwrap();
    assert_eq!(run(&inner, &["hello"]).0, Some(0));
    assert_eq!(run(&inner, &["--forget"]).0, Some(0));
    assert_eq!(std::fs::read_dir(home.join("other")).unwrap().count(), 2);
    // 3. The page: a link with the name that was asked for, also one that leads nowhere.
    symlink(&precious, dir.join("a.html")).unwrap();
    symlink(home.join("new"), dir.join("b.html")).unwrap();
    for name in ["a.html", "b.html"] {
        let (code, text) = run(&inner, &["--page", dir.join(name).to_str().unwrap()]);
        assert!(code == Some(2) && text.contains("is a link"), "{text}");
    }
    assert!(!home.join("new").exists());
    assert_eq!(std::fs::read_to_string(&precious).unwrap(), "precious");
    for d in [dir, home, inner] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// A whole project inside another one: git never brings a folder named `.git`, so nobody else can have filled it, and the
/// list lies where everybody looks for it.
#[test]
fn a_project_inside_another_keeps_its_own_list() {
    let dir = small("outer", "x");
    let inner = dir.join("inner");
    std::fs::create_dir(&inner).unwrap();
    git(&inner, &["init", "-q", "-b", "main"]);
    std::fs::write(inner.join("a"), "hello").unwrap();
    git(&inner, &["add", "-A"]);
    git(&inner, &["commit", "-q", "-m", "one"]);
    assert_eq!(grepback(&inner, &["hello"]).0, Some(0));
    assert!(inner.join(".git/grepback/branches").is_file(), "the list lies somewhere else");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn deletes_only_its_own_files() {
    let dir = small("own", "hi hello");
    let place = dir.join("pages");
    let p = place.to_str().unwrap();
    std::fs::create_dir_all(place.join("grepback")).unwrap();
    let mine = ["my.words", "branches", "grepback/my.words", "grepback/0123456789abcdef0123456789abcdef.words"];
    for f in mine {
        std::fs::write(place.join(f), "my own notes").unwrap();
        // Old enough to be cleaned away.
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(9000);
        std::fs::File::options().write(true).open(place.join(f)).unwrap().set_modified(old).unwrap();
    }
    for a in [&["hi", "--list-dir", p][..], &["hi", "--fresh", "--list-dir", p], &["--forget", "--list-dir", p]] {
        assert_eq!(grepback(&dir, a).0, Some(0));
    }
    for f in mine {
        assert_eq!(std::fs::read_to_string(place.join(f)).unwrap(), "my own notes", "{f}");
    }
    assert_eq!(std::fs::read_dir(place.join("grepback")).unwrap().count(), 2, "its own files are gone");
    let _ = std::fs::remove_dir_all(dir);
}

/// Every command that the program proposes must answer the same question: the options stay.
#[test]
fn proposed_commands_do_what_they_say() {
    let dir = small("again", "oldName OldName my_oldName\n");
    std::fs::create_dir(dir.join("src")).unwrap();
    for n in (0..3).rev() {
        std::fs::write(dir.join("src/b"), "oldName it's\n".repeat(n) + "newName\n").unwrap();
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-qm", "less"]);
    }
    std::fs::write(dir.join("yarn.lock"), "oldName\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "lock"]);
    let asked: [&[&str]; 7] = [
        &["-i", "oldname", "--to", "newname"],
        &["-p", "name", "--to", "newName"],
        &["-s", "old", "--to", "new"],
        &["oldName", "--to", "newName", "--with", "lock"],
        &["oldName", "--to", "newName", "--only", "src"],
        &["oldName", "--to", "newName", "--tip", "main~2"],
        &["oldName it's", "--to", "newName", "--with", "all"],
    ];
    let mut checks = 0;
    for a in asked {
        let (_, text) = grepback(&dir, a);
        let line = text.lines().find(|l| l.contains("--at-most")).unwrap_or_else(|| panic!("{a:?}: {text}"));
        let command = &line[line.find("grepback").unwrap()..];
        // As a shell would do it.
        let run = |c: &str| {
            let c = c.replacen("grepback", &format!("'{}'", env!("CARGO_BIN_EXE_grepback")), 1);
            let o = Command::new("sh").arg("-c").arg(&c).output().unwrap();
            (o.status.code(), String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).into_owned())
        };
        let n: i64 = command.rsplit(' ').next().unwrap().parse().unwrap();
        let (code, says) = run(command);
        assert!(code == Some(0) && says.contains(&format!(" {n} now, {n} allowed")), "{command}: {says}");
        if n > 0 {
            let less = command.rsplit_once(' ').unwrap().0.to_string() + &format!(" {}", n - 1);
            assert_eq!(run(&less).0, Some(1), "{less}");
            checks += 1;
        }
    }
    assert!(checks >= 5, "{checks}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Names of folders, files, branches and versions can hold signs that a terminal obeys.
#[cfg(unix)]
#[test]
fn no_sign_moves_the_cursor() {
    let bad = "x\u{1b}[31mred\u{1b}]0;pwned\u{7}";
    let outer = small("signs", "x");
    let dir = outer.join(bad);
    std::fs::create_dir(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    std::fs::create_dir(dir.join("vendor")).unwrap();
    for f in [format!("{bad}.txt"), format!("vendor/{bad}.txt"), format!("{bad}.min.js")] {
        std::fs::write(dir.join(f), format!("word {bad}\n")).unwrap();
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", bad]);
    std::fs::write(dir.join(format!("{bad}.txt")), "other\n").unwrap();
    git(&dir, &["commit", "-qam", bad]);
    let list: [&[&str]; 12] = [
        &["word"],
        &["word", "--why"],
        &["word", "--to", "other"],
        &["word", "--at-most", "0"],
        &["word", "--base", "HEAD~1"],
        &["--new", "HEAD~1"],
        &["--new", bad],
        &["--left-out"],
        &["--list"],
        &["other", "--tip", bad],
        &["--page", "x.txt"],
        &["--page", bad],
    ];
    for a in list {
        let (_, text) = grepback(&dir, a);
        assert!(!text.contains(['\u{1b}', '\u{7}']) && !text.is_empty(), "{a:?}: {text:?}");
    }
    let _ = std::fs::remove_dir_all(outer);
}

#[test]
fn a_word_that_came_back_tells_why_it_went() {
    let dir = small("back", "cache on");
    for (text, title) in [("off", "Remove cache: it lost data"), ("cache on", "Revert it")] {
        std::fs::write(dir.join("a"), text).unwrap();
        git(&dir, &["commit", "-qam", title]);
    }
    let (code, text) = grepback(&dir, &["cache", "--why"]);
    assert!(code == Some(0) && text.contains("Remove cache: it lost data") && text.contains("Revert it"), "{text}");
    let (_, json) = grepback(&dir, &["cache", "--why", "--json"]);
    assert!(json.contains("\"status\":\"there\"") && json.contains("\"gone_before\":[{\"left\":{"), "{json}");
    assert!(json.contains("\"message\":\"Remove cache: it lost data\",\"came_back\":{"), "{json}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The head of a page and everything that is squeezed in it.
fn opened(data: &[u8]) -> (String, String) {
    let head = u32::from_le_bytes(data[16..20].try_into().unwrap()) as usize;
    let head_text = String::from_utf8_lossy(&data[20..20 + head]).into_owned();
    let mut z = grepback_git::inflate::Inflater::default();
    let mut at = 20 + head;
    let mut all = vec![];
    // Three blocks: words, steps, last lines. All are opened and searched.
    let ends = head_text.replace("last_block\":[", "last_blocks\":[[").replace("]}", "]]}");
    for k in ends.split("_blocks\":[[").skip(1) {
        let n: usize = k.split("]]").next().unwrap().rsplit(',').next().unwrap().parse().unwrap();
        let mut out = vec![];
        z.peek(&[&[0x78, 0x9C][..], &data[at..at + n]].concat(), &mut out, 1 << 16);
        all.extend(out);
        at += n;
    }
    (head_text, String::from_utf8_lossy(&all).into_owned())
}

/// The longest word of a small project is a password. A page once chose it as its first word, in large letters.
#[test]
fn a_page_holds_no_password() {
    for (n, secret) in
        ["password: sunshine4867", "DB_PASS=abcdef1", "u = 'postgres://admin:s3cretPw99@db.example.org/x'"]
            .into_iter()
            .enumerate()
    {
        let word = ["sunshine4867", "abcdef1", "s3cretPw99"][n];
        let dir = small(&format!("password-{n}"), &format!("{secret}\nword\n"));
        std::fs::write(dir.join("a"), "word\nanother\n").unwrap();
        git(&dir, &["commit", "-qam", &format!("away with it: {secret}")]);
        std::fs::write(dir.join("b"), format!("{secret}\n")).unwrap();
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-qm", "again"]);
        let l = grepback_core::list::List::open(&dir, &Default::default(), &Default::default()).unwrap();
        for start in [vec![], vec![word.to_string()]] {
            let o = grepback_core::page::Options {
                name: "x".into(),
                url: None,
                link: None,
                start,
                tales: vec![],
                public: false,
                licence: None,
                most: 1 << 20,
                least: 1,
            };
            let (head, all) = opened(&grepback_core::page::make(&l, &o, &Default::default()).unwrap());
            assert!(head.contains("\"hidden_keys\":1") && all.contains("another"), "{head}");
            assert!(!head.contains(word) && !all.contains(word), "{word} stands in a page:\n{head}\n{all}");
        }
        for a in [&["--new", "9y", "--all"][..], &["word", "--why"], &["another", "--came"], &["--new", "9y", "--json"]]
        {
            let (_, text) = grepback(&dir, a);
            assert!(!text.contains(word), "{a:?} shows {word}:\n{text}");
        }
        let _ = std::fs::remove_dir_all(dir);
        // Also when it stands only in a test, and when the line around it is another one today.
        for (k, now) in [secret, word].into_iter().enumerate() {
            let dir = small(&format!("password-{n}-{k}"), "word\n");
            let name = ["tests/login.txt", "b"][k];
            std::fs::create_dir(dir.join("tests")).unwrap();
            for text in [secret, now, &format!("{now} more")] {
                std::fs::write(dir.join(name), format!("{text}\n")).unwrap();
                git(&dir, &["add", "-A"]);
                git(&dir, &["commit", "-q", "--allow-empty", "-m", "login"]);
            }
            for a in [&["--new", "9y", "--all"][..], &["--new", "9y", "--all", "--json"], &["--new", "9y"]] {
                let (_, text) = grepback(&dir, a);
                assert!(!text.contains(word), "{a:?} shows {word} from {name}:\n{text}");
            }
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// `--was`: one short answer, and never more than was looked at.
#[test]
fn a_short_answer_says_only_what_is_known() {
    let dir = small("was", "stays cache tmpName\n");
    let put = |path: &str, text: &str| {
        std::fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
        std::fs::write(dir.join(path), text).unwrap();
    };
    let save = |title: &str| {
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-qm", title]);
    };
    put("a", "stays newName\n");
    save("Remove the cache: it lost data\n\nMore words");
    put("a", "stays newName cache\n");
    save("Bring it back");
    // On a branch: something that is thrown away again, and the reason why `newName` goes.
    git(&dir, &["checkout", "-qb", "side"]);
    put("b", "redisClient libOnly\n");
    save("Try redis");
    put("b", "nothing\n");
    save("It was too slow");
    put("a", "stays cache\n");
    save("Drop newName, nobody used it");
    git(&dir, &["checkout", "-q", "main"]);
    git(&dir, &["merge", "-q", "--no-ff", "-m", "Merge pull request 12", "side"]);
    put("vendor/x.c", "libOnly tmpName\n");
    save("Copy a library");

    let ask = |a: &[&str]| grepback(&dir, &[a, &["--was"]].concat());
    let has = |a: &[&str], code: i32, parts: &[&str]| {
        let (got, text) = ask(a);
        assert_eq!(got, Some(code), "{a:?}: {text}");
        assert!(text.trim_end().chars().count() <= 600, "{a:?}: {text}");
        for p in parts {
            assert!(text.contains(p), "{a:?} without {p}: {text}");
        }
        text
    };
    has(&["stays"], 0, &["stays: here now, 1 time, since "]);
    has(
        &["cache"],
        0,
        &["cache: here now", "taken out once", "Remove the cache: it lost data", "Bring it back", "--why"],
    );
    // The reason stands on the branch, not in the merge.
    let text = has(&["newName"], 0, &["newName: gone since", "on a merged branch: \"Drop newName, nobody used it\""]);
    assert!(!text.contains("pull request"), "{text}");
    has(
        &["tmpName"],
        0,
        &["gone since", "still stands in files that are not counted: 1 time, for example in vendor/x.c"],
    );
    has(&["redisClient"], 0, &["only tried on a side branch", "Try redis", "It was too slow", "--commits"]);
    // In a file that is not counted, and tried on a branch: both are said, what is there now comes first.
    has(
        &["libOnly"],
        0,
        &["only in files that are not counted: 1 time now", "vendor/x.c", "Also tried on a side branch"],
    );
    has(&["zebra"], 1, &["zebra: never here.", "on no merged branch"]);
    // A branch that nobody has merged yet: the word is not "never" there, and the proposed command finds it.
    git(&dir, &["checkout", "-qb", "feature"]);
    put("d", "waitingName\n");
    save("Wait for a review");
    git(&dir, &["checkout", "-q", "main"]);
    let text = has(
        &["waitingName"],
        0,
        &[
            "not in this history, only on feature, which is not merged into it, 1 time there now.",
            "Wait for a review",
            "--tip feature waitingName --was",
        ],
    );
    assert!(!text.contains("never") && !text.contains("Went"), "{text}");
    has(&["waitingName", "--tip", "feature"], 0, &["here now, 1 time"]);
    let (_, json) = ask(&["waitingName", "--json"]);
    assert!(
        json.contains("\"only_on_branches\"") && json.contains("\"not_merged\":{\"name\":\"feature\",\"now\":1}"),
        "{json}"
    );
    let (code, text) = grepback(&dir, &["waitingName"]);
    assert!(code == Some(1) && text.contains("on feature, which is not merged"), "{text}");
    has(&["zebra"], 1, &["zebra: never here.", "on no branch, merged or not"]);
    git(&dir, &["branch", "-qD", "feature"]);
    has(&["zebra", "--only", "vendor"], 1, &["below these paths", "Only files below vendor were counted"]);
    has(&["stays newName"], 0, &["\"stays newName\": gone since"]);
    has(&["CACHE", "-i"], 0, &["here now"]);
    // Three words are three answers; one that is known is enough.
    let text = has(&["zebra", "stays", "newName"], 0, &["zebra: never", "\n\nstays: here", "\n\nnewName: gone"]);
    assert!(!text.contains("example.com") && !text.contains("Sara"), "{text}");

    let (code, json) = ask(&["newName", "redisClient", "cache", "--json"]);
    assert_eq!(code, Some(0));
    for part in [
        "\"word\":\"newName\",\"status\":\"gone\",\"now\":0,\"came\":{\"commit\":",
        "\"why\":\"Drop newName, nobody used it\",\"why_commit\":\"",
        "\"status\":\"only_on_branches\",\"now\":0,\"came\":null,\"gone\":null,\"why\":null",
        "\"on_branches\":{\"came\":{",
        "\"word\":\"cache\",\"status\":\"there\",\"now\":1",
        "\"gone\":null,\"why\":null,\"why_commit\":null,\"came_back\":1,\"came_in_the_same_change\":[]",
        "\"text\":\"newName: gone since",
    ] {
        assert!(json.contains(part), "without {part}: {json}");
    }

    // Very long names do not make a long answer.
    let long = "x".repeat(99);
    let deep = format!("vendor/{}/{}.c", "d".repeat(120), "f".repeat(120));
    put("c", &format!("{long}\n"));
    put(&deep, &format!("{long}\n"));
    save(&"wordy ".repeat(60));
    put("c", &format!("{}\n", format!("{} ", "y".repeat(99)).repeat(9)));
    save(&"title ".repeat(60));
    has(&[&long, "--only", "vendor", "--only", &"o".repeat(200)], 0, &["only in files that are not counted"]);
    has(&[&long, "--not", &"o".repeat(200)], 0, &["gone since", "left out on purpose"]);
    has(&[&long], 0, &["gone since", "still stands"]);

    // A copy that was cut off: nobody may say "never" or "since".
    let cut = dir.with_extension("cut");
    let _ = std::fs::remove_dir_all(&cut);
    git(&dir, &["clone", "-q", "--depth", "2", &format!("file://{}", dir.display()), cut.to_str().unwrap()]);
    let (code, text) = grepback(&cut, &["zebra", "stays", "--was"]);
    assert_eq!(code, Some(0));
    assert!(text.contains("zebra: not in this copy, which holds only the newest 2 changes"), "{text}");
    assert!(text.contains("stays: here now, 1 time, older than this copy.") && !text.contains("never"), "{text}");
    for d in [dir, cut] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// `--not`, `--only`: a name that names nothing must not look like a good answer.
#[test]
fn a_wrong_path_is_said() {
    let dir = small("paths", "oldName\n");
    for f in ["docs/a.md", "src/b.js"] {
        std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
        std::fs::write(dir.join(f), "oldName\n").unwrap();
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "two"]);
    let (code, text) = grepback(&dir, &["oldName", "--at-most", "2", "--not", "docs/"]);
    assert!(
        code == Some(0) && text.contains("oldName: 2 now") && text.contains("on purpose: files below docs."),
        "{text}"
    );
    let (code, text) = grepback(&dir, &["oldName", "--not", "doc"]);
    assert!(code == Some(0) && text.contains("--not doc: no file of this history has this path"), "{text}");
    assert!(text.contains("it is here 3 times"), "{text}");
    let (code, text) = grepback(&dir, &["oldName", "--at-most", "0", "--only", "srcc"]);
    assert!(code == Some(2) && text.contains("--only srcc: no file of this history lies there"), "{text}");
    assert_eq!(grepback(&dir, &["oldName", "--at-most", "1", "--only", "src"]).0, Some(0));
    let _ = std::fs::remove_dir_all(dir);
}

/// A page for the web, for a project of somebody else: no message, no line, no name in any of its files.
#[test]
fn a_page_in_parts_goes_into_its_folder() {
    let dir = repo("web");
    let out = dir.with_extension("web");
    let _ = std::fs::remove_dir_all(&out);
    let to = format!("{}/", out.display());
    let page =
        |more: &[&str]| grepback(&dir, &[&["--page", to.as_str(), "old_name", "--title", "shown"], more].concat());
    let (code, text) = page(&["--public", "--licence", "MIT"]);
    assert!(code == Some(0) && text.contains("on a web server"), "{text}");
    let mut all = BTreeMap::new();
    files(&out, &mut all);
    let names: Vec<String> =
        all.keys().map(|p| p.strip_prefix(&out).unwrap().display().to_string().replace('\\', "/")).collect();
    for n in ["head.json", "index.html", "ar/index.html"] {
        assert!(names.iter().any(|x| x == n), "{n} is missing: {names:?}");
    }
    let head = std::fs::read_to_string(out.join("head.json")).unwrap();
    assert!(head.contains("\"public\":true") && head.contains("\"licence\":\"MIT\""), "{head}");
    let mut z = grepback_git::inflate::Inflater::default();
    let mut opened = String::new();
    for (path, (data, _)) in &all {
        opened += &String::from_utf8_lossy(data);
        if path.extension().is_some_and(|e| e == "bin") {
            // The first block of each part. In a project this small there is no second one.
            let mut text = vec![];
            z.peek(&[&[0x78, 0x9C][..], data].concat(), &mut text, 1 << 20);
            opened += &String::from_utf8_lossy(&text);
        }
    }
    assert!(opened.contains("old_name"));
    // A password of letters only is a word like any other, also here (docs: rules, not a guarantee). Its line is not shown.
    for bad in ["Take one away", "Sara", "example.com", KEY, "password =", "old_name()"] {
        assert!(!opened.contains(bad), "{bad} stands in a public page");
    }
    // Again: a page of its own. Then with something of the owner in it, that stays.
    std::fs::write(out.join("CNAME"), "example.org").unwrap();
    let (code, text) = page(&[]);
    assert!(code == Some(0) && text.contains("of an older page"), "{text}");
    assert_eq!(std::fs::read_to_string(out.join("CNAME")).unwrap(), "example.org");
    std::fs::write(out.join("head.json"), "mine").unwrap();
    assert_eq!(page(&[]).0, Some(2));
    assert_eq!(std::fs::read_to_string(out.join("head.json")).unwrap(), "mine");
    for d in [dir, out] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Merges are not in the list of commits. When somebody wrote into one, the list alone would tell another story.
#[test]
fn a_merge_that_took_a_word_out_is_not_hidden() {
    let dir = small("hand", "keptWord mergeWord\n");
    let save = |path: &str, text: &str, title: &str| {
        std::fs::write(dir.join(path), text).unwrap();
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-qm", title]);
    };
    git(&dir, &["checkout", "-qb", "side"]);
    save("b", "side\n", "Side work");
    git(&dir, &["checkout", "-q", "main"]);
    save("c", "main\n", "Main work");
    git(&dir, &["merge", "-q", "--no-ff", "--no-commit", "side"]);
    save("a", "keptWord\n", "Merge side");
    let (_, text) = grepback(&dir, &["mergeWord", "--commits"]);
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(text.contains("these commits together make 1, and it is here 0 times now."), "{text}");
    let (_, text) = grepback(&dir, &["keptWord", "--commits"]);
    assert!(!text.contains("Merges are not listed"), "{text}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The base went on after this branch had left it. Then "more" is not the work of this branch, and that is said.
#[test]
fn a_check_against_a_base_that_went_on() {
    let dir = small("parted", "oldName oldName\n");
    let save = |path: &str, text: &str, title: &str| {
        std::fs::write(dir.join(path), text).unwrap();
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-qm", title]);
    };
    git(&dir, &["checkout", "-qb", "feature"]);
    save("b", "something else\n", "Feature");
    git(&dir, &["checkout", "-q", "main"]);
    save("a", "oldName newName\n", "One less");
    git(&dir, &["checkout", "-q", "feature"]);
    let (code, text) = grepback(&dir, &["oldName", "--base", "main"]);
    assert!(code == Some(1) && text.contains("MORE  oldName: 2 now, 1 allowed"), "{text}");
    assert!(
        text.contains("main has changes that are not in this branch yet.") && text.contains("it was here 2"),
        "{text}"
    );
    // The command that it proposes gives the answer that this branch deserves.
    let next = text.lines().find_map(|l| l.split("oldName --base ").nth(1)).unwrap().trim();
    let (code, text) = grepback(&dir, &["oldName", "--base", next]);
    assert!(code == Some(0) && text.contains("ok    oldName: 2 now, 2 allowed"), "{text}");
    // After a merge there is nothing to say: everything of the base is here.
    git(&dir, &["merge", "-q", "-m", "Merge main", "main"]);
    save("b", "oldName oldName\n", "Two more");
    let (code, text) = grepback(&dir, &["oldName", "--base", "main"]);
    assert!(code == Some(1) && !text.contains("not in this branch yet"), "{text}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Arabic as people type it: the word with a hamza is proposed when somebody leaves it away.
#[test]
fn a_letter_in_another_form_is_proposed() {
    let dir = small("hamza", "أهلًا إدارة sara\n");
    for (asked, there) in [("اهلا", "أهلًا"), ("اداره", "إدارة")] {
        let (_, text) = grepback(&dir, &[asked, "--was"]);
        assert!(text.contains(&format!("But here: {there}")), "{text}");
    }
    let _ = std::fs::remove_dir_all(dir);
}
