//! The page: the look, the letters, the texts and the words. [`page`] makes one file that asks for nothing from anywhere;
//! [`web`] makes the page for the web, which loads the words in parts from the place where it lies itself. The rule for
//! that stands in one place, the first `meta` line: a browser that keeps it can fetch nothing else.

use grepback_core::page::{base64, Options};
use grepback_core::Error;
use grepback_git::hash::sha256;

const FORM: &str = include_str!("../../../web/page.html");
const STYLE: &str = include_str!("../../../web/style.css");
const TEXTS: &str = include_str!("../../../web/texts.js");
const READER: &str = include_str!("../../../web/reader.js");
/// Where the words come from: out of the page itself, or in parts from beside it.
const ONE: &str = include_str!("../../../web/one.js");
const PARTS: &str = include_str!("../../../web/parts.js");
const APP: &str = include_str!("../../../web/app.js");
const SIGN: &str = include_str!("../../../web/sign.svg");
const LATIN: &[u8] = include_bytes!("../../../web/fonts/alyamama-latin.woff2");
const ARABIC: &[u8] = include_bytes!("../../../web/fonts/alyamama-arabic.woff2");

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A sentence of `texts.js`, which is one line of JSON: `const TEXTS={"en":{"name":"Grepback",...},"ar":{...}};`
fn text(lang: &str, key: &str) -> String {
    let from = TEXTS.find(&format!("\"{lang}\":{{")).unwrap_or(0);
    let name = format!("\"{key}\":\"");
    let Some(at) = TEXTS[from..].find(&name) else { return String::new() };
    let (mut out, mut signs) = (String::new(), TEXTS[from + at + name.len()..].chars());
    while let Some(c) = signs.next() {
        match c {
            '"' => break,
            '\\' => out.extend(signs.next()),
            c => out.push(c),
        }
    }
    out
}

/// `texts.js` with one language only.
fn of_one_language(lang: &str) -> String {
    let (en, ar) = TEXTS.split_once(",\"ar\":{").unwrap_or((TEXTS, "}};"));
    if lang == "ar" {
        format!("const TEXTS={{\"ar\":{{{ar}")
    } else {
        format!("{en}}};")
    }
}

/// What differs between the forms of the page.
struct Form<'a> {
    name: &'a str,
    lang: &'a str,
    /// For the web: the way from this file to the folder with the parts.
    base: Option<&'a str>,
    latin: String,
    arabic: String,
    notice: String,
    words: usize,
    /// The first words have a sentence of their own, which needs room above the picture.
    told: bool,
    data: String,
}

fn fill(f: &Form) -> Vec<u8> {
    // Each page for the web has its own address for each language, so it carries only the texts of its own.
    let texts = if f.base.is_some() { of_one_language(f.lang) } else { TEXTS.to_string() };
    let script = format!("{texts}\n{READER}\n{}\n{APP}", if f.base.is_some() { PARTS } else { ONE });
    let style = STYLE.replace("@LATIN@", &f.latin).replace("@ARABIC@", &f.arabic);
    let arabic = f.lang == "ar";
    // Only this script may run. One file may fetch nothing at all, a page for the web only from its own place.
    let own = if f.base.is_some() { "font-src 'self'; connect-src 'self'" } else { "font-src data:" };
    let rule = format!(
        "default-src 'none'; script-src 'sha256-{}'; style-src 'unsafe-inline'; {own}; img-src data: blob:; \
         base-uri 'none'; form-action 'none'",
        base64(&sha256(script.as_bytes()))
    );
    let mut out = String::with_capacity(FORM.len() + style.len() + script.len() + f.data.len() + 9000);
    let mut rest = FORM;
    while let Some(at) = rest.find('@') {
        let end = rest[at + 1..].find('@').map_or(rest.len(), |n| at + 2 + n);
        out += &rest[..at];
        match &rest[at..end] {
            "@HTML@" => {
                out += &format!(" lang=\"{}\" dir=\"{}\"", f.lang, if arabic { "rtl" } else { "ltr" });
                if let Some(b) = f.base {
                    out += &format!(" data-web=\"{b}\"");
                }
            }
            "@RULE@" => out += &rule,
            "@NAME@" => out += &escape(f.name),
            "@LEAD@" => out += &escape(&text(f.lang, "lead")),
            // The letters of the first picture, so that it does not change its form after a moment.
            "@LETTERS@" if f.base.is_some() => {
                for x in [Some(&f.latin), arabic.then_some(&f.arabic)].into_iter().flatten() {
                    out += &format!("<link rel=\"preload\" href=\"{x}\" as=\"font\" type=\"font/woff2\" crossorigin>");
                }
            }
            "@LETTERS@" => {}
            "@OTHER@" => {
                out += match (f.base, arabic) {
                    (None, _) => "?lang=ar",
                    (_, true) => "../",
                    (_, false) => "ar/",
                }
            }
            "@TO@" => out += if arabic { "en" } else { "ar" },
            "@NOTICE@" => out += &f.notice,
            "@COUNT@" => out += &format!("{}{}", f.words.clamp(1, 3), if f.told { " told" } else { "" }),
            "@STYLE@" => out += &style,
            "@ICON@" => out += &base64(SIGN.as_bytes()),
            "@SIGN@" => out += &SIGN.replacen("<svg ", "<svg class=\"sign\" aria-hidden=\"true\" ", 1),
            "@DATA@" => out += &f.data,
            "@SCRIPT@" => out += &script,
            other => out += other,
        }
        rest = &rest[end..];
    }
    out += rest;
    // The texts stand in the page before the script runs. Each such tag is written `data-t="key" ...></`.
    let head = out.find("<script").unwrap_or(out.len());
    let (mut done, mut rest) = (String::with_capacity(out.len() + 6000), &out[..head]);
    while let Some(at) = rest.find("data-t=\"") {
        let key = rest[at + 8..].split('"').next().unwrap_or("");
        let end = at + rest[at..].find('>').map_or(0, |n| n + 1);
        done += &rest[..end];
        done += &escape(&text(f.lang, key));
        rest = &rest[end..];
    }
    done += rest;
    done += &out[head..];
    done.into_bytes()
}

/// `told` in `web/app.js`: of a sentence of its own the page shows above the picture what holds no number.
fn shown_above(own: &(String, String)) -> bool {
    own.0.split(". ").any(|s| !s.contains('{'))
}

/// The page for the web, in both languages: `index.html`, `ar/index.html` and the letters, with names that change with
/// their content. It loads `head.json` and the parts of [`grepback_core::page::make_parts`], which lie beside `index.html`.
pub fn web(o: &Options) -> Result<Vec<(String, Vec<u8>)>, Error> {
    let named = |name: &str, b: &[u8]| {
        let hash: String = sha256(b)[..8].iter().map(|x| format!("{x:02x}")).collect();
        (format!("{name}-{hash}.woff2"), b.to_vec())
    };
    let letters = [named("latin", LATIN), named("arabic", ARABIC)];
    let form = |lang: &str, base: &str| {
        let mut notice = String::new();
        if o.public {
            notice += &format!("<p class=\"dim public\">{}", escape(&text(lang, "p.notice")));
            if let Some(l) = &o.licence {
                notice += &format!(" {}", escape(&text(lang, "p.licence").replace("{l}", l)));
            }
            notice += "</p>";
        }
        fill(&Form {
            name: &o.name,
            lang,
            base: Some(base),
            latin: format!("{base}{}", letters[0].0),
            arabic: format!("{base}{}", letters[1].0),
            notice,
            words: o.start.len(),
            told: o.tales.iter().any(|t| t.words == o.start && t.own.as_ref().is_some_and(shown_above)),
            data: String::new(),
        })
    };
    let pages = [("index.html".to_string(), form("en", "")), ("ar/index.html".to_string(), form("ar", "../"))];
    Ok(pages.into_iter().chain(letters).collect())
}

/// The page as one file, with the packed list in it. It opens from the disk.
pub fn page(name: &str, data: &[u8]) -> Vec<u8> {
    let font = |b: &[u8]| format!("data:font/woff2;base64,{}", base64(b));
    fill(&Form {
        name,
        lang: "en",
        base: None,
        latin: font(LATIN),
        arabic: font(ARABIC),
        notice: String::new(),
        words: 1,
        told: false,
        data: format!("<script type=\"text/plain\" id=\"data\">{}</script>\n", base64(data)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use grepback_core::story::Tale;
    fn options() -> Options {
        Options {
            name: "a<b>\"&".into(),
            url: None,
            link: None,
            start: vec!["one".into(), "two".into()],
            tales: vec![],
            public: true,
            licence: Some("LGPL-2.1 <or later>".into()),
            most: 1 << 20,
            least: 1,
        }
    }
    /// What a browser would fetch by itself, or a way out.
    const BAD: [&str; 8] =
        ["src=", "url(http", "url(fonts", "@import", "XMLHttp", "sendBeacon", "WebSocket", "import("];

    #[test]
    fn is_one_file() {
        let p = String::from_utf8(page("a<b>\"&", b"data")).unwrap();
        assert!(p.contains("<title>a&lt;b&gt;&quot;&amp; - Grepback</title>"));
        assert!(p.contains(&base64(b"data")) && !p.contains("@SCRIPT@") && !p.contains("@LATIN@"));
        for bad in BAD {
            assert!(!p.contains(bad), "{bad}");
        }
        // Only the page for the web may load something.
        assert!(!p.contains("fetch(") && !p.contains("connect-src") && !p.contains("data-web="));
        // The script must not end before its end, and the data must stand before it.
        assert_eq!(p.matches("</script>").count(), 2);
        assert!(p.contains("default-src 'none'; script-src 'sha256-"));
    }
    #[test]
    fn the_page_for_the_web_loads_only_from_its_own_place() {
        let all = web(&options()).unwrap();
        let get = |n: &str| String::from_utf8(all.iter().find(|f| f.0 == n).unwrap().1.clone()).unwrap();
        for (file, base, lang) in [("index.html", "", "en"), ("ar/index.html", "../", "ar")] {
            let p = get(file);
            assert!(p.contains(&format!(" data-web=\"{base}\"")) && p.contains(&format!("<html lang=\"{lang}\"")));
            assert!(p.contains("default-src 'none'; script-src 'sha256-") && p.contains("connect-src 'self';"));
            assert_eq!(p.matches("fetch(").count(), 1);
            for bad in BAD {
                assert!(!p.contains(bad), "{bad}");
            }
            // Every file that it names is there.
            for x in p.split("url(").skip(1).filter_map(|x| x.split(')').next()) {
                assert!(all.iter().any(|f| format!("{base}{}", f.0) == x), "{x}");
            }
            // The notice and the licence stand in the page itself, before anything is loaded, and are no HTML.
            assert!(p.contains(&escape(&text(lang, "p.notice"))) && p.contains("LGPL-2.1 &lt;or later&gt;"));
            assert!(p.contains("class=\"stage n2\"") && p.contains("<title>a&lt;b&gt;"));
        }
        // Room for a sentence only when there is one for just these words.
        let tale = |w: &[&str], s: &str| Tale {
            words: w.iter().map(|w| w.to_string()).collect(),
            key: String::new(),
            own: Some((s.into(), s.into())),
        };
        for (w, s, yes) in [
            (&["one", "two"][..], "Two words. {most}", true),
            (&["one", "two"], "{most}", false),
            (&["one"], "One word.", false),
        ] {
            let p = web(&Options { tales: vec![tale(w, s)], ..options() }).unwrap();
            assert_eq!(String::from_utf8_lossy(&p[0].1).contains("class=\"stage n2 told\""), yes, "{w:?} {s}");
        }
        assert!(!String::from_utf8(web(&Options { public: false, ..options() }).unwrap()[0].1.clone())
            .unwrap()
            .contains("class=\"dim public\""));
    }
    #[test]
    fn texts_stand_in_the_page_before_the_script() {
        assert_eq!(text("en", "lead"), "Type any word. See its life in this project.");
        assert_eq!(text("ar", "field"), "الكلمة");
        assert_eq!(text("ar", "no such text"), "");
        let of = |l: &str| of_one_language(l);
        assert!(of("en").contains(&text("en", "lead")) && !of("en").contains(&text("ar", "lead")));
        assert!(of("ar").contains(&text("ar", "lead")) && !of("ar").contains(&text("en", "lead")));
        for l in ["en", "ar"] {
            assert!(of(l).starts_with(&format!("const TEXTS={{\"{l}\":{{\"name\":")) && of(l).ends_with("\"}};"));
        }
        let p = String::from_utf8(page("x", b"")).unwrap();
        let tags = FORM.matches("data-t=\"").count();
        assert!(tags > 20);
        assert_eq!(p.split("<script").next().unwrap().matches("data-t=\"").count(), tags);
        for x in p.split("<script").next().unwrap().split("data-t=\"").skip(1) {
            assert!(x.split('>').nth(1).unwrap().split('<').next().unwrap().len() > 1, "{x}");
        }
    }
}
