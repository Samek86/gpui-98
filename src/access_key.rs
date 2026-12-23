//! Win32-style access keys in labels: `"&File"` underlines `F`,
//! `"ファイル(&F)"` underlines `F`, `"&&"` is a literal ampersand.

/// A parsed label: display text plus the byte range to underline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessLabel {
    pub text: String,
    /// Byte range of the access-key character within `text`.
    pub underline: Option<(usize, usize)>,
    /// The access key itself, lowercased for matching.
    pub key: Option<char>,
}

pub fn parse(label: &str) -> AccessLabel {
    let mut text = String::with_capacity(label.len());
    let mut underline = None;
    let mut key = None;
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.next() {
                Some('&') => text.push('&'),
                Some(next) => {
                    let start = text.len();
                    text.push(next);
                    if underline.is_none() {
                        underline = Some((start, text.len()));
                        key = Some(next.to_lowercase().next().unwrap_or(next));
                    }
                }
                None => text.push('&'),
            }
        } else {
            text.push(c);
        }
    }
    AccessLabel {
        text,
        underline,
        key,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_label() {
        let l = parse("OK");
        assert_eq!(l.text, "OK");
        assert_eq!(l.underline, None);
        assert_eq!(l.key, None);
    }

    #[test]
    fn leading_access_key() {
        let l = parse("&File");
        assert_eq!(l.text, "File");
        assert_eq!(l.underline, Some((0, 1)));
        assert_eq!(l.key, Some('f'));
    }

    #[test]
    fn japanese_suffix_access_key() {
        let l = parse("ファイル(&F)");
        assert_eq!(l.text, "ファイル(F)");
        let (s, e) = l.underline.unwrap();
        assert_eq!(&l.text[s..e], "F");
        assert_eq!(l.key, Some('f'));
    }

    #[test]
    fn escaped_ampersand() {
        let l = parse("Rock && Roll");
        assert_eq!(l.text, "Rock & Roll");
        assert_eq!(l.key, None);
    }

    #[test]
    fn trailing_ampersand_is_literal() {
        let l = parse("A&");
        assert_eq!(l.text, "A&");
        assert_eq!(l.key, None);
    }

    #[test]
    fn only_first_key_underlined() {
        let l = parse("&A &B");
        assert_eq!(l.text, "A B");
        assert_eq!(l.underline, Some((0, 1)));
    }
}
