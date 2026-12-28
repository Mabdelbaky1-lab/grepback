//! Writes JSON. Two brackets and a comma do not need a library.

#[derive(Default)]
pub struct Json {
    pub out: String,
    comma: bool,
}
impl Json {
    fn next(&mut self) -> &mut Self {
        if self.comma {
            self.out.push(',');
        }
        self.comma = true;
        self
    }
    pub fn key(&mut self, k: &str) -> &mut Self {
        self.text(k);
        self.out.push(':');
        self.comma = false;
        self
    }
    pub fn text(&mut self, s: &str) -> &mut Self {
        self.next().out.push('"');
        for c in s.chars() {
            match c {
                '"' => self.out.push_str("\\\""),
                '\\' => self.out.push_str("\\\\"),
                '\n' => self.out.push_str("\\n"),
                // `<` is written as a number, so that the text can stand inside a page.
                c if c < ' '
                    || c == '<'
                    || ('\u{7f}'..='\u{9f}').contains(&c)
                    || c == '\u{2028}'
                    || c == '\u{2029}' =>
                {
                    self.out.push_str(&format!("\\u{:04x}", c as u32))
                }
                c => self.out.push(c),
            }
        }
        self.out.push('"');
        self
    }
    pub fn number(&mut self, n: i64) -> &mut Self {
        self.next().out.push_str(&n.to_string());
        self
    }
    pub fn yes(&mut self, b: bool) -> &mut Self {
        self.next().out.push_str(if b { "true" } else { "false" });
        self
    }
    pub fn null(&mut self) -> &mut Self {
        self.next().out.push_str("null");
        self
    }
    pub fn object(&mut self, f: impl FnOnce(&mut Self)) -> &mut Self {
        self.wrap('{', '}', f)
    }
    pub fn list(&mut self, f: impl FnOnce(&mut Self)) -> &mut Self {
        self.wrap('[', ']', f)
    }
    fn wrap(&mut self, a: char, b: char, f: impl FnOnce(&mut Self)) -> &mut Self {
        self.next().out.push(a);
        self.comma = false;
        f(self);
        self.out.push(b);
        self.comma = true;
        self
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn writes() {
        let mut j = super::Json::default();
        j.object(|j| {
            j.key("a").number(-1).key("b").list(|j| {
                j.text("x\"\n</script>").null().yes(true);
            });
            j.key("c").object(|_| {});
        });
        assert_eq!(j.out, r#"{"a":-1,"b":["x\"\n\u003c/script>",null,true],"c":{}}"#);
    }
}
