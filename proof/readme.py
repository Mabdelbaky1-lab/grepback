#!/usr/bin/env python3
"""Runs every command of the first page and of docs/ exactly as it stands there: python3 -I proof/readme.py GREPBACK PYTHON-STDNUM
The commands are taken out of the files, not copied by hand. They run in an invented project that has a getUser and a version
v2.1; those that fetch something get it from this computer. It also looks whether both languages show the same commands,
whether every file that is named is there, and whether the answers that are shown are the real ones. Ends with 1 when not."""
import json, os, re, shutil, subprocess, sys, tempfile
root = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
gb, stdnum = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
FILES = ["README.md", "README.ar.md", "docs/build.md", "docs/agents.md", "docs/how.md"]
HOME = "https://github.com/Mabdelbaky1-lab/grepback"
bad = seen = 0
def ok(what, yes, more=""):
    global bad, seen
    seen += 1; bad += not yes
    print(("ok     " if yes else "WRONG  ") + what + ("" if yes else "\n" + str(more)[-1500:]))
text = {f: open(os.path.join(root, f), encoding="utf-8").read() for f in FILES}

# ---- what stands there
def blocks(t): return re.findall(r"^```(\w*)\n(.*?)^```$", t, re.S | re.M)
def is_command(c): return re.match(r"(grepback|git|cargo|chmod|\./\w+\.sh)( |$)", c)
def inline(t):
    t = re.sub(r"^```.*?^```$", "", t, flags=re.S | re.M)
    return [c.replace("&lt;", "<") for c in re.findall(r"`([^`\n]+)`", t) + re.findall(r"<code[^>]*>([^<]+)</code>", t) if is_command(c)]
for f in FILES:
    ok(f + ": every link to a file leads to one", *(lambda gone: (not gone, gone))(
        [x for x in re.findall(r"""(?:src|href|srcset)="([^"#]+)"|\]\(([^)#]+)\)""", text[f]) for x in x
         if x and "://" not in x and not os.path.exists(os.path.join(root, os.path.dirname(f), x))]))
def shown(f): return sorted(set(inline(text[f]))), [b for b in blocks(text[f])]
ok("both languages show the same commands", shown("README.md") == shown("README.ar.md"), (shown("README.md"), shown("README.ar.md")))
for f in ("README.md", "README.ar.md"): ok(f + ": the first command stands in the first 1,900 letters", 0 < text[f].find("grepback Boston\n") < 1900, text[f].find("grepback Boston\n"))
version = re.search(r'^version = "(.*)"', open(os.path.join(root, "Cargo.toml")).read(), re.M).group(1)
named = set(sum((re.findall(r"grepback-(\d+\.\d+\.\d+)-|/v(\d+\.\d+\.\d+)", t) for t in text.values()), []))
named = {x for p in named for x in p if x}
ok("the documents name the version %s" % version, version.startswith("0.") or named == {version}, named)

# ---- where the commands run
lab = tempfile.mkdtemp(prefix="grepback-readme-")
try:
    def sh(script, cwd, code=0, more=None):
        e = dict(os.environ, HOME=lab, PATH=os.path.join(lab, "bin") + os.pathsep + os.environ["PATH"], GIT_CONFIG_GLOBAL=os.path.join(lab, "gitconfig"),
                 GIT_CONFIG_NOSYSTEM="1", XDG_CACHE_HOME=os.path.join(lab, "cache"), NO_COLOR="1")
        e.update(more or {})
        r = subprocess.run(["bash", "-c", script], cwd=cwd, env=e, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        return r.returncode == code, r.stdout.decode("utf-8", "replace")
    os.mkdir(os.path.join(lab, "bin")); shutil.copy(gb, os.path.join(lab, "bin", "grepback"))
    # What is fetched from the web lies here instead: this project as it is committed, and python-stdnum.
    subprocess.run(["git", "clone", "-q", "--bare", root, os.path.join(lab, "self.git")], check=True)
    head = subprocess.run(["git", "-C", root, "rev-parse", "HEAD"], stdout=subprocess.PIPE, check=True).stdout.decode().strip()
    subprocess.run(["git", "-C", os.path.join(lab, "self.git"), "update-ref", "--no-deref", "HEAD", head], check=True)
    with open(os.path.join(lab, "gitconfig"), "w") as c:
        c.write('[user]\n\tname = Sara Example\n\temail = sara@example.com\n[init]\n\tdefaultBranch = main\n[protocol "file"]\n\tallow = always\n')
        for near, far in ((lab + "/self.git", HOME), (stdnum, "https://github.com/arthurdejong/python-stdnum")):
            c.write('[url "file://%s"]\n\tinsteadOf = %s\n' % (near, far))
    done, said = sh("""set -e
git init -q --bare ../origin.git; git init -q .; git remote add origin ../origin.git
save() { git add -A; git commit -qm "$1"; }
for k in 1 2 3 4 5 6; do echo "getUser($k)  // Boston"; done > a.js; echo 'raise ValueError(' > b.py; echo 'redis' > old.txt; save "Start"; git tag v2.1
for k in 1 2 3; do echo "getUser($k)"; done > a.js; for k in 4 5 6; do echo "fetchUser($k) cache"; done >> a.js; rm old.txt; mkdir .github; echo "words: getUser" > .github/check.yml; save "Move to fetchUser"
git push -q origin main; git fetch -q""", (os.makedirs(os.path.join(lab, "app")), os.path.join(lab, "app"))[1])
    ok("the invented project is made", done, said)
    app = os.path.join(lab, "app")

    # ---- run them
    # These two find nothing, and say so with 1: nobody has a word NAME.
    ends = {"grepback NAME --was": 1, "grepback NAME --why": 1}
    # The first one runs this script. The others are no whole commands, or belong to the project itself.
    not_here = {"./check.sh": "it runs this script", "git log -S": "the name of a question, not a whole command"}
    ran = set()
    for f in FILES:
        for c in inline(text[f]):
            if c in ran: continue
            ran.add(c)
            if c in not_here: print("       %s: not run, %s" % (c, not_here[c])); continue
            if c.startswith("./"): ok(c, *sh(c, root, more={"HOME": os.environ["HOME"], "GIT_CONFIG_GLOBAL": "/dev/null"})); continue
            if c.startswith("chmod"): continue
            if c.startswith("cargo"):
                done, said = sh(c, lab, more={"HOME": os.environ["HOME"], "CARGO_NET_GIT_FETCH_WITH_CLI": "true", "CARGO_INSTALL_ROOT": lab + "/got", "CARGO_TARGET_DIR": lab + "/build",
                                "CARGO_HOME": lab + "/cargo", "RUSTUP_HOME": os.environ.get("RUSTUP_HOME", os.path.expanduser("~/.rustup"))})
                ok(c, done and os.path.exists(lab + "/got/bin/grepback"), said); continue
            ok(c, *sh(c, app, ends.get(c, 0)))
        for kind, b in blocks(text[f]):
            if kind == "yaml":
                # GitLab: the lines of the script, with this program in place of the one from the web.
                lines = re.findall(r"^    - (?!if:)(.*)$", b, re.M) if "GIT_DEPTH" in b else []
                if not lines: continue
                w = os.path.join(lab, "gitlab"); shutil.copytree(app, w)
                name = re.search(r"file=(\S+)", b).group(1)
                subprocess.run(["tar", "-czf", os.path.join(lab, name), "-C", os.path.join(lab, "bin"), "grepback"], check=True)
                near = 'wget() { shift; for x in "$@"; do case "$x" in */SHA256SUMS) (cd "%s"; shasum -a 256 *.tar.gz) > SHA256SUMS;; *) cp "%s/${x##*/}" .;; esac; done; }; command -v sha256sum > /dev/null || sha256sum() { shasum -a 256 "$@"; }\n' % (lab, lab)
                ok(f + ": the script for GitLab", *sh("set -e\n" + near + "\n".join(lines), w, more={"CI_MERGE_REQUEST_DIFF_BASE_SHA": "v2.1"}))
                ok(f + ": the script for GitLab stops a wrong program", *(lambda r: (r[0] and "FAILED" in r[1], r[1]))(sh("set -e\n" + near.replace("cp ", "echo x > ${x##*/}; : ") + "\n".join(lines), w, 1, {"CI_MERGE_REQUEST_DIFF_BASE_SHA": "v2.1"})))
            elif b.startswith("#!/bin/sh"):
                hook = os.path.join(app, ".git/hooks/pre-push"); open(hook, "w").write(b)
                ok("chmod +x .git/hooks/pre-push", *sh("chmod +x .git/hooks/pre-push && git push -q origin main", app))
                done, said = sh("echo 'getUser(9)' >> a.js; git commit -qam more; git push origin main", app, 1)
                ok(f + ": the hook stops a push with one more getUser, and shows the line", done and "MORE" in said and "getUser(9)" in said, said)
                sh("git reset -q --hard HEAD~1", app); os.remove(hook)
            elif b.startswith("$ "):
                c, said = b[2:].split("\n", 1)
                r = sh(c, stdnum)[1]
                ok(f + ": the answer that is shown is the real one: " + c, r == said, r)
            elif is_command(b):
                # A block with a folder of its own is one script.
                where = lab if "clone" in b else app
                for c in ([b] if "clone" in b else b.strip().split("\n")):
                    if c not in ran: ran.add(c); ok(c.strip().replace("\n", " ; "), *sh("set -e\n" + c, where, ends.get(c, 0)))
finally:
    shutil.rmtree(lab, ignore_errors=True)
print("%d things tried, %d wrong" % (seen, bad))
sys.exit(1 if bad else 0)
