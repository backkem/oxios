//! Reads and writes property lists as XML: the form in which an iPhone is told of an app, of what it may do and of what
//! its folder holds.
//!
//! What is read is what such files are written with: dictionaries, lists, texts, numbers, `true` and `false`, dates and
//! data. The binary form is refused. The text is not trusted: none makes this panic.

mod base64;

use std::collections::BTreeMap;
use std::fmt;

/// A value of a property list.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Value {
    /// `<string>`
    Text(String),
    /// `<integer>`
    Whole(i64),
    /// `<real>`, as it is written there.
    Real(String),
    /// `<true/>` or `<false/>`
    Truth(bool),
    /// `<date>`, as it is written there: `2026-12-26T10:00:00Z`. Two of them compare as their times do.
    Date(String),
    /// `<data>`
    Data(Vec<u8>),
    /// `<array>`
    List(Vec<Value>),
    /// `<dict>`
    Dict(BTreeMap<String, Value>),
}

impl Value {
    /// The text, if it is one.
    pub fn text(&self) -> Option<&str> {
        match self {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The list, if it is one.
    pub fn list(&self) -> Option<&[Value]> {
        match self {
            Value::List(list) => Some(list),
            _ => None,
        }
    }

    /// The dictionary, if it is one.
    pub fn dict(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Value::Dict(dict) => Some(dict),
            _ => None,
        }
    }

    /// A dictionary of these.
    pub fn of<const N: usize>(entries: [(&str, Value); N]) -> Value {
        Value::Dict(entries.map(|(key, value)| (key.to_owned(), value)).into())
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Value {
        Value::Text(text.to_owned())
    }
}

/// Why a text is no property list that is understood here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(String);

impl Error {
    fn new(why: impl Into<String>) -> Error {
        Error(why.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// The property list `value` as a file.
pub fn write(value: &Value) -> String {
    let mut text = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n",
    );
    put(&mut text, value, 0);
    text.push_str("</plist>\n");
    text
}

fn put(text: &mut String, value: &Value, depth: usize) {
    let deep = "\t".repeat(depth);
    let mut line = |line: &str| {
        text.push_str(&deep);
        text.push_str(line);
        text.push('\n');
    };
    match value {
        Value::Text(it) => line(&format!("<string>{}</string>", escaped(it))),
        Value::Whole(it) => line(&format!("<integer>{it}</integer>")),
        Value::Real(it) => line(&format!("<real>{}</real>", escaped(it))),
        Value::Truth(it) => line(&format!("<{it}/>")),
        Value::Date(it) => line(&format!("<date>{}</date>", escaped(it))),
        Value::Data(it) => line(&format!("<data>{}</data>", base64::write(it))),
        Value::List(all) if all.is_empty() => line("<array/>"),
        Value::Dict(all) if all.is_empty() => line("<dict/>"),
        Value::List(all) => {
            line("<array>");
            all.iter().for_each(|value| put(text, value, depth + 1));
            text.push_str(&format!("{deep}</array>\n"));
        }
        Value::Dict(all) => {
            line("<dict>");
            for (key, value) in all {
                text.push_str(&format!("{deep}\t<key>{}</key>\n", escaped(key)));
                put(text, value, depth + 1);
            }
            text.push_str(&format!("{deep}</dict>\n"));
        }
    }
}

/// `text` as it stands between two tags.
fn escaped(text: &str) -> String {
    let text = text.replace('&', "&amp;");
    text.replace('<', "&lt;").replace('>', "&gt;")
}

/// How deep lists and dictionaries may lie in one another.
const DEEPEST: usize = 32;

/// Reads the text of a property list.
///
/// # Errors
/// It is none, or holds something not known here.
pub fn read(text: &str) -> Result<Value, Error> {
    let mut read = Reader { rest: text };
    let root = read.next()?;
    if !root.starts_with("plist") || root.ends_with('/') {
        return Err(Error::new("it is no property list in XML"));
    }
    let first = read.next()?;
    let value = read.value(first, 0)?;
    if read.next()? != "/plist" {
        return Err(Error::new("there is more in it than one value"));
    }
    if !read.rest.trim().is_empty() {
        return Err(Error::new("something follows its end"));
    }
    Ok(value)
}

/// What is left to read.
struct Reader<'a> {
    rest: &'a str,
}

impl<'a> Reader<'a> {
    /// The next tag, without its brackets; whatever is said to a reader of XML alone is passed over.
    fn next(&mut self) -> Result<&'a str, Error> {
        loop {
            let (before, rest) = self.until("<")?;
            if !before.trim().is_empty() {
                let why = format!("`{}` stands between two tags", before.trim());
                return Err(Error::new(why));
            }
            self.rest = rest;
            if rest.starts_with("!--") {
                self.rest = self.until("-->")?.1;
            } else {
                let (tag, rest) = self.until(">")?;
                self.rest = rest;
                if !tag.starts_with(['?', '!']) {
                    return Ok(tag.trim_end());
                }
            }
        }
    }

    /// What is before `end`, and after it.
    fn until(&self, end: &str) -> Result<(&'a str, &'a str), Error> {
        let found = self.rest.split_once(end);
        found.ok_or_else(|| Error::new(format!("it ends where `{end}` was to come")))
    }

    /// The value that begins with `tag`.
    fn value(&mut self, tag: &str, depth: usize) -> Result<Value, Error> {
        if depth > DEEPEST {
            return Err(Error::new("too many lists lie in one another"));
        }
        Ok(match tag {
            "string" => Value::Text(self.text("string")?),
            "string/" => Value::Text(String::new()),
            "integer" => {
                let text = self.text("integer")?;
                let whole = text.trim().parse();
                Value::Whole(whole.map_err(|_| Error::new(format!("`{text}` is no whole number")))?)
            }
            "real" => {
                let text = self.text("real")?;
                match text.parse::<f64>() {
                    Ok(_) => Value::Real(text),
                    Err(_) => return Err(Error::new(format!("`{text}` is no number"))),
                }
            }
            "date" => {
                let text = self.text("date")?;
                match text.len() == 20 && plain(&text) {
                    true => Value::Date(text),
                    false => return Err(Error::new(format!("`{text}` is no date"))),
                }
            }
            "data" => {
                let bytes = base64::read(&self.text("data")?);
                Value::Data(bytes.ok_or_else(|| Error::new("a `<data>` is not in base 64"))?)
            }
            "data/" => Value::Data(Vec::new()),
            "true/" => Value::Truth(true),
            "false/" => Value::Truth(false),
            "array/" => Value::List(Vec::new()),
            "dict/" => Value::Dict(BTreeMap::new()),
            "array" => {
                let mut all = Vec::new();
                loop {
                    match self.next()? {
                        "/array" => return Ok(Value::List(all)),
                        tag => all.push(self.value(tag, depth + 1)?),
                    }
                }
            }
            "dict" => {
                let mut all = BTreeMap::new();
                loop {
                    match self.next()? {
                        "/dict" => return Ok(Value::Dict(all)),
                        "key" => {}
                        tag => {
                            return Err(Error::new(format!("`<{tag}>` where a `<key>` was to be")));
                        }
                    }
                    let key = self.text("key")?;
                    let tag = self.next()?;
                    let value = self.value(tag, depth + 1)?;
                    if all.insert(key.clone(), value).is_some() {
                        return Err(Error::new(format!("`{key}` is there twice")));
                    }
                }
            }
            other => return Err(Error::new(format!("`<{other}>` is not understood here"))),
        })
    }

    /// The text up to the end of `tag`.
    fn text(&mut self, tag: &str) -> Result<String, Error> {
        let (text, rest) = self.until(&format!("</{tag}>"))?;
        self.rest = rest;
        let mut plain = String::new();
        let mut parts = text.split('&');
        plain.push_str(parts.next().unwrap_or_default());
        for part in parts {
            let known = [
                ("amp;", '&'),
                ("lt;", '<'),
                ("gt;", '>'),
                ("quot;", '"'),
                ("apos;", '\''),
            ];
            let found = known
                .iter()
                .find_map(|(name, c)| Some((c, part.strip_prefix(name)?)));
            let (c, rest) =
                found.ok_or_else(|| Error::new(format!("`&{part}` is not understood")))?;
            plain.push(*c);
            plain.push_str(rest);
        }
        match text.contains('<') {
            true => Err(Error::new(format!("a tag inside of `<{tag}>`"))),
            false => Ok(plain),
        }
    }
}

/// Whether `text` is of the form `2026-12-26T10:00:00Z`.
fn plain(text: &str) -> bool {
    let like = "0000-00-00T00:00:00Z".bytes();
    let mut each = text.bytes().zip(like);
    each.all(|(b, like)| {
        if like == b'0' {
            b.is_ascii_digit()
        } else {
            b == like
        }
    })
}

#[cfg(test)]
mod tests;
