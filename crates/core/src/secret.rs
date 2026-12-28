//! What looks like a password or a key is hidden. This is a set of rules, not a guarantee: nobody can tell from one line
//! that `sunshine` is a password. Every text of a repository that leaves this library for a person, a program or a page
//! goes through [`line`], [`word`] or [`plain`]; there is no other way out.

/// Beginnings that well-known services give to their keys.
const STARTS: [&str; 30] = [
    "AKIA",
    "ASIA",
    "AIza",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "xoxa-",
    "sk-",
    "sk_live_",
    "rk_live_",
    "pk_live_",
    "npm_",
    "pypi-",
    "eyJ",
    "SG.",
    "ya29.",
    "sk_test_",
    "rk_test_",
    "pk_test_",
    "whsec_",
    "shpat_",
    "dop_v1_",
    "hf_",
    "AGE-SECRET-KEY-",
];
fn hide(s: &str) -> String {
    let start: String = s.chars().take(4).collect();
    format!("{start}…({} hidden)", s.chars().count().saturating_sub(4))
}

/// Random letters, as in a key: long, mixed, and not like a name that somebody made up of words.
fn random(s: &str) -> bool {
    if s.len() < 20 || !s.is_ascii() {
        return false;
    }
    let count = |f: fn(&u8) -> bool| s.bytes().filter(f).count();
    let (digits, upper, lower) =
        (count(u8::is_ascii_digit), count(u8::is_ascii_uppercase), count(u8::is_ascii_lowercase));
    if s.bytes().all(|b| b.is_ascii_hexdigit()) {
        // Names of objects and checksums are public. 40 and 64 digits are those of git; 32 is often a key.
        return s.len() >= 32 && s.len() != 40 && s.len() != 64 && digits > 0 && upper + lower > 0;
    }
    // How often the kind of letter changes. In `getUserName2` seldom, in `aB3xK9q` all the time.
    let kind = |b: u8| (b.is_ascii_digit(), b.is_ascii_uppercase());
    let b = s.as_bytes();
    let turns = b.windows(2).filter(|w| kind(w[0]) != kind(w[1])).count();
    // Names are made of words: `Win32_UI_Input_KeyboardAndMouse`.
    let words: usize = s.split(|c: char| !c.is_ascii_lowercase()).map(str::len).filter(|n| *n > 3).sum();
    let mixed = digits >= 2 && upper >= 2 && lower >= 2 && turns * 10 >= s.len() * 4 && words * 5 < s.len() * 2;
    // Small letters and digits only: `k3v9x0q2m7...`.
    mixed || s.len() >= 24 && digits >= 4 && digits + lower == s.len() && turns * 4 >= s.len()
}
fn key(s: &str) -> bool {
    let known = STARTS.iter().any(|k| {
        s.strip_prefix(k).is_some_and(|rest| {
            rest.len() >= 12 && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
    });
    known && s.bytes().any(|b| b.is_ascii_digit()) || random(s)
}

/// Is this word something that must not be shown whole?
pub fn is_secret(w: &str) -> bool {
    key(w)
}
pub fn word(w: &str) -> String {
    if key(w) {
        hide(w)
    } else {
        w.to_string()
    }
}

/// A text without signs that move the cursor, change colors or turn the direction. For names of folders, files, branches
/// and versions, and for errors: all of them can come from a stranger.
pub fn plain(s: &str) -> String {
    let bad = |c: &char| c.is_control() || matches!(*c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    s.chars().map(|c| if c == '\t' { ' ' } else { c }).filter(|c| !bad(c)).collect()
}

/// A line of a file or of a message, short enough for a screen, without control characters and without secrets.
pub fn line(s: &str) -> String {
    let clean = plain(s);
    let mut out = String::with_capacity(clean.len());
    let mut at = 0;
    for f in finds(&clean) {
        out += &clean[at..f.from];
        // The first letters of a key tell whose key it is. Of a password nothing is shown, not even how long it is.
        out += &if f.value { "[hidden]".into() } else { hide(&clean[f.from..f.to]) };
        at = f.to;
    }
    let mut out = addresses(&(out + &clean[at..]));
    if out.contains("PRIVATE KEY") && out.contains("-----") {
        return "-----BEGIN … PRIVATE KEY----- (hidden)".into();
    }
    if out.chars().count() > 240 {
        out = out.chars().take(239).collect::<String>() + "…";
    }
    out
}
/// The words that stand in the secrets of a line and look like one. A page does not list them.
pub fn words_of(line: &[u8], give: &mut impl FnMut(&[u8])) {
    // Two quick looks first. Nearly all lines hold no word that could be given, or no sign of a secret.
    if line.len() > 5000 || !line.split(|b| !in_word(*b)).any(looks_like_one) {
        return;
    }
    if !line.windows(3).any(|w| SIGNS[0][w[0] as usize] & SIGNS[1][w[1] as usize] & SIGNS[2][w[2] as usize] != 0) {
        return;
    }
    let text = String::from_utf8_lossy(line);
    for f in finds(&text) {
        crate::words::all(&text.as_bytes()[f.from..f.to], &mut |w| {
            if looks_like_one(w) {
                give(w);
            }
        });
    }
}
fn looks_like_one(w: &[u8]) -> bool {
    w.len() >= 6 && w.iter().any(u8::is_ascii_digit) && w.iter().any(u8::is_ascii_alphabetic)
}
fn in_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b > 127
}
/// Three letters, small or large, without which [`finds`] finds nothing but whole keys, which hide themselves. For each of
/// the three places and each byte: one bit for every sign that has this byte there.
static SIGNS: [[u16; 256]; 3] = {
    const ALL: [&[u8; 3]; 12] =
        [b"pas", b"pwd", b"sec", b"tok", b"key", b"cre", b"://", b"ear", b"asi", b"cur", b"mys", b"mar"];
    let mut t = [[0; 256]; 3];
    let mut k = 0;
    while k < 36 {
        let b = ALL[k / 3][k % 3];
        t[k % 3][b as usize] |= 1 << (k / 3);
        t[k % 3][b.to_ascii_uppercase() as usize] |= 1 << (k / 3);
        k += 1;
    }
    t
};

struct Find {
    from: usize,
    to: usize,
    /// It is hidden because of what stands before it, not because of its own look.
    value: bool,
}
/// All secrets of a line, in order, none inside another one.
fn finds(s: &str) -> Vec<Find> {
    let mut all = vec![];
    keys(s, &mut all);
    let mut value = |from: usize, to: usize| {
        if from < to {
            all.push(Find { from, to, value: true });
        }
    };
    in_addresses(s, &mut value);
    after_names(s, &mut value);
    in_commands(s, &mut value);
    all.sort_by_key(|f| (f.from, !f.value));
    let mut out: Vec<Find> = vec![];
    for f in all {
        match out.last_mut() {
            Some(l) if f.from < l.to => {
                l.to = l.to.max(f.to);
                l.value |= f.value;
            }
            _ => out.push(f),
        }
    }
    out
}
/// Runs that look like a key by themselves.
fn keys(s: &str, out: &mut Vec<Find>) {
    let inside = |c: char| c.is_ascii_alphanumeric() || "-_.+/=".contains(c);
    let mut at = 0;
    while let Some(from) = s[at..].find(inside).map(|n| at + n) {
        let to = s[from..].find(|c| !inside(c)).map_or(s.len(), |n| from + n);
        if key(&s[from..to]) {
            out.push(Find { from, to, value: false });
        } else {
            let mut k = from;
            for piece in s[from..to].split_inclusive(['=', '/']) {
                let text = piece.trim_end_matches(['=', '/']);
                if key(text) {
                    out.push(Find { from: k, to: k + text.len(), value: false });
                }
                k += piece.len();
            }
        }
        at = to;
    }
}
/// `scheme://name:password@host`
fn in_addresses(s: &str, give: &mut impl FnMut(usize, usize)) {
    for (k, _) in s.match_indices("://") {
        let from = k + 3;
        let end = s[from..].find(|c: char| c.is_whitespace() || "/?#\"'`<>".contains(c)).map_or(s.len(), |n| from + n);
        let Some(at) = s[from..end].rfind('@').map(|n| from + n) else { continue };
        let Some(colon) = s[from..at].find(':').map(|n| from + n) else { continue };
        if !stands_for_another(&s[colon + 1..at]) {
            give(colon + 1, at);
        }
    }
}
/// `password = ...`, `"token": "..."`, `DB_PASS=...`, `--password ...`, `setPassword("...")`
fn after_names(s: &str, give: &mut impl FnMut(usize, usize)) {
    let name = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let mut at = 0;
    while let Some(from) = s[at..].find(name).map(|n| at + n) {
        let to = s[from..].find(|c| !name(c)).map_or(s.len(), |n| from + n);
        at = to;
        if !names_a_secret(&s[from..to]) {
            continue;
        }
        let skip = |k: usize, signs: &str| s[k..].find(|c| !signs.contains(c)).map_or(s.len(), |n| k + n);
        let mut k = skip(skip(to, "\"'`]"), " ");
        let sign = ["===", "!==", "==", "!=", "=>", ":=", "=", ":", "("].into_iter().find(|x| s[k..].starts_with(x));
        let sign = match sign {
            Some(x) => x,
            None if s[from..to].starts_with("--") && k > to => "",
            None => continue,
        };
        k += sign.len();
        // `password: str = "..."`
        let next = skip(k, " ");
        let word = s[next..].find(|c| !name(c)).map_or(s.len(), |n| next + n);
        let after = skip(word, " |?");
        if sign == ":" && next < word && s[after..].starts_with('=') && !s[after..].starts_with("==") {
            k = after + 1;
        }
        let call = sign == "(";
        k = skip(k, " ([");
        // `b"..."`, `f'...'`
        let mark = skip(k, "bBrRfFuU@$");
        if mark - k <= 2 && s[mark..].starts_with(['"', '\'', '`']) {
            k = mark;
        }
        if let Some(q) = s[k..].chars().next().filter(|c| "\"'`".contains(*c)) {
            // `print("Password: " + name + " ok")`: this sign ends a text, it does not begin one.
            if s[..from].matches(q).count() % 2 == 1 && !s[to..k].contains(q) {
                continue;
            }
            let mut end = k + 1;
            while let Some(n) = s[end..].find(q) {
                end += n;
                if !s[..end].ends_with('\\') {
                    break;
                }
                end += 1;
            }
            let end = if s[end..].starts_with(q) { end } else { s.len() };
            let value = &s[k + 1..end];
            let size = value.chars().count();
            if size >= if call { 6 } else { 4 } && !(call && value.contains(' ')) && !stands_for_another(value) {
                give(k + 1, end);
                at = end;
            }
        } else if !call && !["===", "!==", "==", "!="].contains(&sign) {
            let end = s[k..].find(char::is_whitespace).map_or(s.len(), |n| k + n);
            let end = k + s[k..end].trim_end_matches([',', ';', ')', '}', ']', '"', '\'', '`']).len();
            // Nothing else stands in this line: a file with settings.
            let front = s[..from].trim_start().trim_start_matches(['-', '#', '/', '*', '+', '>', '"', '\'', ' ']);
            let first = front.split(' ').next().unwrap_or("");
            let front = if ["export", "set", "env", "ENV", "let", "const", "var"].contains(&first) {
                front[first.len()..].trim_start()
            } else {
                front
            };
            let rest = s[end..].trim_start();
            let alone = !front.contains(' ') && (rest.is_empty() || rest.starts_with('#') || rest.starts_with("//"));
            if is_value(&s[k..end], alone || sign.is_empty()) {
                give(k, end);
                at = end;
            }
        }
    }
}
/// Does this text without quotes stand for itself, or is it code? `alone`: it is the only thing behind the name.
fn is_value(v: &str, alone: bool) -> bool {
    const CODE: [&str; 38] = [
        "string",
        "text",
        "bytes",
        "None",
        "null",
        "true",
        "false",
        "True",
        "False",
        "undefined",
        "bool",
        "boolean",
        "number",
        "object",
        "char",
        "varchar",
        "optional",
        "required",
        "Optional",
        "String",
        "SecretStr",
        "const",
        "self",
        "this",
        "function",
        "lambda",
        "await",
        "async",
        "return",
        "request",
        "inherit",
        "input",
        "getpass",
        "hidden",
        "auto",
        "default",
        "password",
        "never",
    ];
    const OWNERS: [&str; 22] = [
        "self", "this", "args", "os", "process", "config", "settings", "env", "request", "req", "ctx", "options",
        "opts", "params", "data", "user", "cfg", "conf", "app", "props", "state", "secrets",
    ];
    let size = v.chars().count();
    if size < 4 || CODE.contains(&v) || v.contains(['(', '[', '{', '<']) || stands_for_another(v) {
        return false;
    }
    if v.split_once(['.', '-']).is_some_and(|x| OWNERS.contains(&x.0)) || v.contains("::") || v.contains("->") {
        return false;
    }
    let letters = v.chars().any(char::is_alphabetic);
    if v.chars().any(|c| c.is_ascii_digit()) {
        return letters || alone && v.bytes().all(|b| b.is_ascii_digit());
    }
    // Letters only. A name of a variable often says itself what it holds: `password = new_password`.
    let own = v.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(names_a_secret);
    alone && !own && letters && !v.contains(['+', '|', '&', '?', '*', '/', '.', '_', ',', ';'])
}
/// `${TOKEN}`, `$TOKEN`, `<your token>`, `{{ token }}`, `%s`, `****`: the secret itself stands somewhere else.
fn stands_for_another(v: &str) -> bool {
    let v = v.trim();
    let name = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
    let same = v.chars().next().is_some_and(|c| !c.is_alphanumeric() || c == 'x' || c == 'X')
        && v.chars().all(|c| v.starts_with(c));
    v.is_empty()
        || v == "[hidden]"
        || v.contains("${")
        || v.contains("$(")
        || v.contains("{{")
        || v.contains("#{")
        || v.starts_with('{') && v.ends_with('}')
        || v.starts_with('<') && v.ends_with('>')
        || v.starts_with('%') && v.len() <= 3
        || v.strip_prefix('$').is_some_and(name)
        || same
}
/// Passwords in what people type: `mysql -pSECRET`, `curl -u name:SECRET`, `Authorization: Basic SECRET`.
fn in_commands(s: &str, give: &mut impl FnMut(usize, usize)) {
    let end = |k: usize| s[k..].find(|c: char| c.is_whitespace() || "\"'`,;)".contains(c)).map_or(s.len(), |n| k + n);
    let has = |words: &[&str]| words.iter().any(|w| s.contains(w));
    let mut flag = |sign: &str, need: usize, colon: bool| {
        for (k, _) in s.match_indices(sign) {
            let from = k + sign.len() + s[k + sign.len()..].starts_with(['"', '\'']) as usize;
            let to = end(from);
            let from = if colon { s[from..to].find(':').map_or(to, |n| from + n + 1) } else { from };
            if to - from >= need && !stands_for_another(&s[from..to]) {
                give(from, to);
            }
        }
    };
    if has(&["mysql", "mariadb"]) {
        flag(" -p", 4, false);
    }
    if has(&["sshpass"]) {
        flag(" -p ", 4, false);
        flag(" -p", 4, false);
    }
    if has(&["curl", "wget", "http"]) {
        flag(" -u ", 1, true);
        flag(" --user ", 1, true);
        flag(" --user=", 1, true);
    }
    if has(&["uthorization", "-H "]) {
        flag("Basic ", 8, false);
        flag("Bearer ", 8, false);
    }
}
/// Is this the name of something secret: `password`, `DB_PASS`, `apiToken`, `secret-key`?
fn names_a_secret(name: &str) -> bool {
    const ENDS: [&str; 15] = [
        "password",
        "passwd",
        "passphrase",
        "passcode",
        "secret",
        "token",
        "credential",
        "credentials",
        "apikey",
        "accesskey",
        "privatekey",
        "secretkey",
        "authkey",
        "signingkey",
        "encryptionkey",
    ];
    const OF_KEYS: [&str; 18] = [
        "api",
        "auth",
        "access",
        "private",
        "secret",
        "encryption",
        "signing",
        "master",
        "session",
        "license",
        "service",
        "client",
        "shared",
        "deploy",
        "ssh",
        "admin",
        "webhook",
        "hmac",
    ];
    let parts: Vec<String> = name.split('-').flat_map(crate::words::parts).map(str::to_ascii_lowercase).collect();
    let Some(last) = parts.last() else { return false };
    let whole = parts.concat();
    ENDS.iter().any(|e| whole.ends_with(e))
        || ["pass", "pwd", "pw"].contains(&last.as_str())
        || last == "key" && parts.iter().any(|p| OF_KEYS.contains(&p.as_str()))
        || whole.contains("secretkey")
}

/// Addresses of mail are hidden, too: they belong to people. `git@host.example:path` is no such address.
fn addresses(s: &str) -> String {
    let front = |c: char| c.is_alphanumeric() || "._%+-".contains(c);
    let back = |c: char| c.is_ascii_alphanumeric() || ".-".contains(c);
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('@') {
        let from =
            rest[..at].rfind(|c| !front(c)).map_or(0, |k| k + rest[k..].chars().next().map_or(1, char::len_utf8));
        let end = rest[at + 1..].find(|c| !back(c)).map_or(rest.len(), |k| at + 1 + k);
        let host = rest[at + 1..end].trim_end_matches('.');
        let country = host.rsplit_once('.').map_or("", |x| x.1);
        let mail = from < at
            && country.len() > 1
            && country.bytes().all(|b| b.is_ascii_alphabetic())
            && !rest[at + 1 + host.len()..].starts_with(':');
        if mail {
            out += &rest[..from];
            out += "[address hidden]";
            rest = &rest[at + 1 + host.len()..];
        } else {
            out += &rest[..=at];
            rest = &rest[at + 1..];
        }
    }
    out + rest
}
/// A message without the lines in which people sign: `Signed-off-by: ...`, `Reviewed-by: ...`.
pub fn message(m: &str) -> String {
    let signs = |l: &str| {
        let name = l.split_once(':').map_or("", |x| x.0).to_ascii_lowercase();
        name == "cc" || name.ends_with("-by") && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
    };
    let lines: Vec<String> = m.lines().filter(|l| !signs(l.trim())).map(line).collect();
    lines.join("\n").trim_end().to_string()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hides_keys_and_keeps_code() {
        let pat = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0");
        for (text, bad) in [
            (format!("token = \"{pat}\""), pat.as_str()),
            (format!("curl -H 'Bearer {pat}'"), pat.as_str()),
            ("password: 'correcthorse'".into(), "correcthorse"),
            ("DB_PASSWORD=hunter2hunter2".into(), "hunter2hunter2"),
            ("\"api_key\": \"abcdef123456\"".into(), "abcdef123456"),
            ("x = 'q7ZpL2mX9vRt4KsW8nYb'".into(), "q7ZpL2mX9vRt4KsW8nYb"),
            ("AKIAIOSFODNN7EXAMPLE".into(), "AKIAIOSFODNN7EXAMPLE"),
        ] {
            assert!(!line(&text).contains(bad), "{}", line(&text));
        }
        // The ways in which people really write them down.
        let hex = "93cf4220c917b85386088659";
        for (text, bad) in [
            ("  password: sunshine4867".into(), "sunshine"),
            ("password: sunshine".into(), "sunshine"),
            ("password = summer2024x".into(), "summer"),
            ("PASSWORD=abc1234".into(), "abc1"),
            ("export DB_PASS=abcd".into(), "abcd"),
            (format!("  token: {hex}"), &hex[..6]),
            (format!("SECRET_KEY_BASE: {hex}{hex}0123456789abcdef"), &hex[..6]),
            ("api_token = k3v9x0q2m7k3v9x0q2m7k3v9x0q2m7ab".into(), "k3v9"),
            ("password = \"correct horse battery staple\"".into(), "horse"),
            ("password = \"pa$$word99x\"".into(), "word99"),
            ("\"pass\": \"swordfish77\"".into(), "fish"),
            ("auth_key = \"swordfish77abc\"".into(), "fish"),
            ("password = [ \"swordfish77\" ]".into(), "fish"),
            ("config['password'] = 'swordfish'".into(), "fish"),
            ("password: str = \"swordfish\"".into(), "fish"),
            ("setPassword('swordfish77')".into(), "fish"),
            ("mysql -u root -pSwordfish77 shop".into(), "fish"),
            ("tool --password swordfish --now".into(), "fish"),
            ("curl -u sara:swordfish https://example.org".into(), "fish"),
            ("postgres://admin:s3cretPw99@db.example.org/app".into(), "s3cret"),
            ("url = 'https://admin:hunter@example.org/x'".into(), "hunter"),
            ("Authorization: Basic c2FyYTpzZWNyZXQxMjM0".into(), "c2Fy"),
            ("key k3v9x0q2m7k3v9x0q2m7k3v9x0q2m7k3v9x0q2m7".into(), "k3v9x0q2m7"),
            ("key bfch59qicxf7atwef83yntyo5zgehx6102emt41h".into(), "59qicxf7"),
        ] as [(String, &str); 24]
        {
            assert!(!line(&text).contains(bad), "{text} -> {}", line(&text));
        }
        for fine in [
            "if (password === null) return useLayoutEffectWithoutWarning;",
            "raise ValueError('password is too short for this')",
            "commit e69de29bb2d1d6434b8b29ae775ad8c2e48c5391",
            "Win32_UI_Input_KeyboardAndMouse",
            "http2ServerRequestHandler, sha256_file_contents_v2, test_x86_64_linux_gnu_abi3",
            "كلمة السر = صحيحة",
            "def login(user: str, password: str) -> bool:",
            "  password: string;",
            "token = next(tokens)",
            "password = os.environ['DB_PASSWORD']",
            "token = self.token2",
            "password = new_password",
            "password: ${{ secrets.DB_PASSWORD }}",
            "PASSWORD=$DB_PASSWORD",
            "print(\"Password: \" + name + \" ok\")",
            "Password: at least eight letters",
            "max_tokens: 4096, compass: 1234, monkey = 12345",
            "key = row[0]",
            "https://example.org/@sara:x",
            "see http://example.org:8080/a",
            "Bearer tokens and Basic access",
            "sha512crypt256rounds5000iterations",
        ] {
            assert_eq!(line(fine), fine);
        }
        assert_eq!(line("a\u{1b}[31mb\u{202E}c"), "a[31mbc");
        assert_eq!(plain("a\u{1b}]0;x\u{7}\tb\n"), "a]0;x b");
        let mut found = vec![];
        let mut give = |w: &[u8]| found.push(String::from_utf8_lossy(w).into_owned());
        words_of(b"password: sunshine4867", &mut give);
        words_of(b"sunshine1111 = 4", &mut give);
        words_of(b"db = 'postgres://admin:hunter2x@db/x'; password = \"correct horse\"", &mut give);
        assert_eq!(found, ["sunshine4867", "hunter2x"]);
        assert_eq!(line("by <sara.k@mail.example.org>, é.b@x.example."), "by <[address hidden]>, [address hidden].");
        for fine in ["git clone git@host.example:a/b", "@app.route('/x')", "a @ b", "x@y", "كلمة@"] {
            assert_eq!(line(fine), fine);
        }
        assert_eq!(
            message("Fix it\n\nBecause.\n\nSigned-off-by: Sara Example\nCc: list\nOne-by-one: a, b"),
            "Fix it\n\nBecause.\n\nOne-by-one: a, b"
        );
    }
}
