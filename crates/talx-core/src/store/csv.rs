//! Reading and writing comma-separated lists, as spreadsheets and other dictation apps make them.

/// Rows of fields. Understands quotes with commas, line breaks and doubled quotes inside, a byte
/// order mark, and the semicolons or tabs some spreadsheets use instead of commas.
pub fn read(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let separator = [',', '\t', ';'].into_iter().find(|s| first.contains(*s)).unwrap_or(',');
    let mut rows = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let (row, after) = quoted_row(rest, separator).unwrap_or_else(|| plain_row(rest, separator));
        rest = after;
        if row.iter().any(|f| !f.is_empty()) {
            rows.push(row);
        }
    }
    rows
}

/// `None` when a quote is never closed.
fn quoted_row(text: &str, separator: char) -> Option<(Vec<String>, &str)> {
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if quoted {
            if c != '"' {
                field.push(c);
            } else if chars.next_if(|(_, next)| *next == '"').is_some() {
                field.push('"');
            } else {
                quoted = false;
            }
        } else if c == '"' && field.trim().is_empty() {
            field.clear();
            quoted = true;
        } else if c == separator {
            row.push(tidy(&field));
            field.clear();
        } else if c == '\n' || c == '\r' {
            row.push(tidy(&field));
            return Some((row, &text[at + 1..]));
        } else {
            field.push(c);
        }
    }
    row.push(tidy(&field));
    (!quoted).then_some((row, ""))
}

/// One line taken literally, so a stray quote costs its own line and not the rest of the file.
fn plain_row(text: &str, separator: char) -> (Vec<String>, &str) {
    let end = text.find(['\n', '\r']).unwrap_or(text.len());
    let row = text[..end].split(separator).map(|f| tidy(f.trim().trim_matches('"'))).collect();
    (row, text.get(end + 1..).unwrap_or(""))
}

/// Also drops characters nobody can see, which would make a word that never matches.
fn tidy(field: &str) -> String {
    let visible = |c: &char| !matches!(c, '\u{200B}' | '\u{2060}' | '\u{FEFF}');
    let plain: String = field.chars().filter(visible).collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn line<'a>(fields: impl IntoIterator<Item = &'a str>) -> String {
    let quoted = |f: &str| {
        if f.contains([',', ';', '\t', '"', '\n', '\r']) || f.trim() != f {
            format!("\"{}\"", f.replace('"', "\"\""))
        } else {
            f.to_string()
        }
    };
    let mut line = fields.into_iter().map(quoted).collect::<Vec<_>>().join(",");
    line.push('\n');
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_spreadsheets_write() {
        for (text, rows) in [
            ("a,b\r\nc,d", vec![vec!["a", "b"], vec!["c", "d"]]),
            ("\u{feff}one\n\n  two \n", vec![vec!["one"], vec!["two"]]),
            ("\"a, b\",\"say \"\"hi\"\"\"\n\"x\ny\",z", vec![vec!["a, b", "say \"hi\""], vec!["x y", "z"]]),
            ("a;b\nc;d", vec![vec!["a", "b"], vec!["c", "d"]]),
            ("ok\n\"never closed\nstill here", vec![vec!["ok"], vec!["never closed"], vec!["still here"]]),
            ("5\" nail", vec![vec!["5\" nail"]]),
            ("a,\u{200B}", vec![vec!["a", ""]]),
        ] {
            assert_eq!(read(text), rows, "{text:?}");
        }
    }

    #[test]
    fn what_is_written_reads_back() {
        let fields = ["Priya", "say \"hi\"", "a, b", "नमस्ते"];
        assert_eq!(read(&line(fields)), [fields]);
    }
}
