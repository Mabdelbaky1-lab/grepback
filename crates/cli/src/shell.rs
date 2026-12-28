//! What is different from one computer to the next: how a path is written, what a shell takes as one word, and whether the
//! window can show colors and blocks. Each rule is told which system it is, so all of them can be tried on one computer.

/// A path below the project as git writes it: `src/main.rs`, also when somebody typed `.\src\main.rs` on Windows. Other
/// systems allow `\` in a name, so there it stays.
pub fn below(path: &str, windows: bool) -> String {
    let path = if windows { path.replace('\\', "/") } else { path.to_string() };
    path.trim_start_matches("./").to_string()
}

/// Does this name mean a folder? `site/`, on Windows also `site\`.
pub fn is_folder(path: &str, windows: bool) -> bool {
    path.ends_with('/') || windows && path.ends_with('\\')
}

/// One word of a command, so that the shell takes it as it is. On Windows the quotes fit for PowerShell, for cmd and for the
/// Bash that comes with Git: without quotes that one would swallow each `\` of a path.
pub fn typed(w: &str, windows: bool) -> String {
    let plain = |c: char| c.is_alphanumeric() || "_-./:,=@+".contains(c);
    if !w.is_empty() && w.chars().all(plain) {
        w.to_string()
    } else if windows {
        // A name of a file never holds a quote there; a piece of code can.
        // A `\` at the end would take the closing quote with it, so it stands there twice.
        let end = w.len() - w.trim_end_matches('\\').len();
        format!("\"{}{}\"", w.replace('"', "\\\""), "\\".repeat(end))
    } else if !w.contains(['"', '$', '`', '\\', '!']) {
        format!("\"{w}\"")
    } else {
        format!("'{}'", w.replace('\'', "'\\''"))
    }
}

/// Can this window show colors and take a line back? `set` reads a variable of the surroundings.
/// Old windows of Windows print the signs for colors as rubbish. The new ones name themselves.
pub fn has_colors(set: impl Fn(&str) -> Option<String>, windows: bool) -> bool {
    match set("TERM") {
        Some(t) if t == "dumb" => false,
        Some(t) if !t.is_empty() => true,
        _ if windows => {
            ["WT_SESSION", "ANSICON", "TERM_PROGRAM"].iter().any(|k| set(k).is_some_and(|v| !v.is_empty()))
                || set("ConEmuANSI").is_some_and(|v| v == "ON")
        }
        _ => true,
    }
}

/// Will the blocks of a picture arrive as blocks? Not when the language of the terminal is one without them, and not on
/// Windows behind `|` or `>`: there the next program reads the bytes with old letters. The window itself is fine.
pub fn has_blocks(set: impl Fn(&str) -> Option<String>, window: bool, windows: bool) -> bool {
    let language = ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(|k| set(k).filter(|v| !v.is_empty()));
    match language {
        Some(l) => {
            let l = l.to_ascii_lowercase();
            l.contains("utf-8") || l.contains("utf8") || windows && window
        }
        // Nothing is said: most likely it is UTF-8.
        None => window || !windows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_of_windows() {
        assert_eq!(below(r".\src\main.rs", true), "src/main.rs");
        assert_eq!(below(r"src\tests\", true), "src/tests/");
        assert_eq!(below("./src", false), "src");
        assert_eq!(below(r"odd\name", false), r"odd\name");
        assert!(is_folder(r"site\", true) && is_folder("site/", true) && !is_folder(r"site\", false));
        assert!(!is_folder("site", true));
    }
    #[test]
    fn every_shell_takes_it() {
        assert_eq!(typed(r"C:\work\app", true), r#""C:\work\app""#);
        assert_eq!(typed(r"C:\work\", true), r#""C:\work\\""#);
        assert_eq!(typed("main~2", true), r#""main~2""#);
        assert_eq!(typed(r"C:\my work\app", true), r#""C:\my work\app""#);
        assert_eq!(typed(r#"say("hi")"#, true), r#""say(\"hi\")""#);
        assert_eq!(typed(r"C:\work", false), r"'C:\work'");
        assert_eq!(typed("it's", false), "\"it's\"");
        assert_eq!(typed("a $b's", false), r"'a $b'\''s'");
        assert_eq!(typed("كلمة", true), "كلمة");
    }
    #[test]
    fn colors_and_blocks() {
        let with =
            |list: &'static [(&str, &str)]| move |k: &str| list.iter().find(|x| x.0 == k).map(|x| x.1.to_string());
        assert!(has_colors(with(&[("TERM", "xterm-256color")]), false) && has_colors(with(&[]), false));
        assert!(!has_colors(with(&[("TERM", "dumb")]), false));
        // The old window of Windows says nothing about itself.
        assert!(!has_colors(with(&[]), true) && !has_colors(with(&[("ConEmuANSI", "OFF")]), true));
        assert!(has_colors(with(&[("WT_SESSION", "1b2c")]), true) && has_colors(with(&[("TERM", "cygwin")]), true));

        assert!(has_blocks(with(&[]), false, false) && has_blocks(with(&[("LANG", "ar_SA.UTF-8")]), true, false));
        assert!(!has_blocks(with(&[("LANG", "C")]), true, false));
        assert!(!has_blocks(with(&[("LC_ALL", "POSIX"), ("LANG", "en_US.UTF-8")]), false, false));
        assert!(has_blocks(with(&[]), true, true) && !has_blocks(with(&[]), false, true));
        assert!(has_blocks(with(&[("LANG", "en_US.UTF-8")]), false, true));
    }
}
