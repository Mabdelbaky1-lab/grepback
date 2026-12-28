//! The page as one file: the look, the letters, the texts and the packed list. It asks for nothing from anywhere, and
//! the rule for that stands in one place, the first `meta` line: a browser that keeps it can fetch nothing at all.

use grepback_core::page::{base64, Options};
use grepback_core::Error;
use grepback_git::hash::sha256;

const FORM: &str = include_str!("../../../web/page.html");
const STYLE: &str = include_str!("../../../web/style.css");
const TEXTS: &str = include_str!("../../../web/texts.js");
const READER: &str = include_str!("../../../web/reader.js");
const APP: &str = include_str!("../../../web/app.js");
const SIGN: &str = include_str!("../../../web/sign.svg");
const LATIN: &[u8] = include_bytes!("../../../web/fonts/alyamama-latin.woff2");
const ARABIC: &[u8] = include_bytes!("../../../web/fonts/alyamama-arabic.woff2");

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The page for the web, in both languages: `index.html`, `ar/index.html` and the files that these two need, with names
/// that change with their content. It loads `head.json` and the parts of [`grepback_core::page::make_parts`], which lie
/// beside `index.html`.
pub fn web(_o: &Options) -> Result<Vec<(String, Vec<u8>)>, Error> {
    grepback_core::not_yet("the page for the web")
}

pub fn page(name: &str, data: &[u8]) -> Vec<u8> {
    let script = format!("{TEXTS}\n{READER}\n{APP}");
    let font = |b: &[u8]| format!("data:font/woff2;base64,{}", base64(b));
    let style = STYLE.replace("@LATIN@", &font(LATIN)).replace("@ARABIC@", &font(ARABIC));
    // Only this script may run, and nothing may be fetched.
    let rule = format!(
        "default-src 'none'; script-src 'sha256-{}'; style-src 'unsafe-inline'; font-src data:; img-src data: blob:; \
         base-uri 'none'; form-action 'none'",
        base64(&sha256(script.as_bytes()))
    );
    let mut out = String::with_capacity(FORM.len() + style.len() + script.len() + data.len() * 4 / 3 + 100);
    let mut rest = FORM;
    while let Some(at) = rest.find('@') {
        let end = rest[at + 1..].find('@').map_or(rest.len(), |n| at + 2 + n);
        out += &rest[..at];
        match &rest[at..end] {
            "@RULE@" => out += &rule,
            "@NAME@" => out += &escape(name),
            "@STYLE@" => out += &style,
            "@ICON@" => out += &base64(SIGN.as_bytes()),
            "@SIGN@" => out += &SIGN.replacen("<svg ", "<svg class=\"sign\" aria-hidden=\"true\" ", 1),
            "@DATA@" => out += &base64(data),
            "@SCRIPT@" => out += &script,
            other => out += other,
        }
        rest = &rest[end..];
    }
    out += rest;
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn is_one_file() {
        let p = String::from_utf8(page("a<b>\"&", b"data")).unwrap();
        assert!(p.contains("<title>a&lt;b&gt;&quot;&amp; - Grepback</title>"));
        assert!(p.contains(&base64(b"data")) && !p.contains("@SCRIPT@") && !p.contains("@LATIN@"));
        // Nothing that a browser would fetch by itself.
        for bad in
            ["src=", "url(http", "url(fonts", "@import", "fetch(", "XMLHttp", "sendBeacon", "WebSocket", "import("]
        {
            assert!(!p.contains(bad), "{bad}");
        }
        // The script must not end before its end, and the data must stand before it.
        assert_eq!(p.matches("</script>").count(), 2);
        assert!(p.contains("default-src 'none'; script-src 'sha256-") && !p.contains("connect-src"));
    }
}
