// SPDX-License-Identifier: GPL-2.0-or-later
//! Credentials seen on the wire are hidden before they reach the model: HTTP Authorization,
//! Cookie and Set-Cookie values, PASS/AUTH/LOGIN lines of mail and FTP, in packet trees, bytes
//! and followed streams.

pub const HIDDEN: &str = "[nascosto]";

/// Field names whose values are credentials.
pub fn secret_field(abbr: &str, text: &str) -> bool {
    matches!(abbr, "http.authorization" | "http.cookie" | "http.set_cookie" | "http.proxy_authorization" | "http.cookie_pair" | "http2.headers.authorization" | "http2.headers.cookie") || secret_text(text)
}

pub fn secret_text(t: &str) -> bool {
    let u = t.trim_start().to_ascii_uppercase();
    u.starts_with("PASS ") || u.starts_with("AUTH ") || (u.contains(" LOGIN ") && u.split_whitespace().count() >= 4) || u.starts_with("AUTHORIZATION:") || u.starts_with("PROXY-AUTHORIZATION:") || u.starts_with("COOKIE:") || u.starts_with("SET-COOKIE:")
}

/// A line of text with any credential it carries hidden (the word before it kept).
pub fn line(t: &str) -> String {
    if !secret_text(t) {
        if let Some(p) = t.find("PASS ") {
            return format!("{}PASS {HIDDEN}", &t[..p]);
        }
        return t.to_owned();
    }
    let trimmed = t.trim_start();
    let lead = &t[..t.len() - trimmed.len()];
    if let Some(colon) = trimmed.find(':') {
        if !trimmed[..colon].contains(' ') {
            return format!("{lead}{}: {HIDDEN}", &trimmed[..colon]);
        }
    }
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    let keep = if words.len() > 2 && words[1].eq_ignore_ascii_case("LOGIN") { 2 } else { 1 };
    format!("{lead}{} {HIDDEN}", words[..keep.min(words.len())].join(" "))
}

/// A hex dump of `data` with the masked byte ranges shown as `**`.
pub fn hex_dump(data: &[u8], masked: &[(usize, usize)], max: usize) -> String {
    let hide = |i: usize| masked.iter().any(|&(s, l)| i >= s && i < s + l);
    let mut s = String::new();
    for (row, chunk) in data.chunks(16).enumerate().take(max.div_ceil(16)) {
        let base = row * 16;
        s.push_str(&format!("{:04x}  ", base));
        for i in 0..16 {
            match chunk.get(i) {
                Some(_) if hide(base + i) => s.push_str("** "),
                Some(b) => s.push_str(&format!("{b:02x} ")),
                None => s.push_str("   "),
            }
            if i == 7 {
                s.push(' ');
            }
        }
        s.push(' ');
        for (i, &b) in chunk.iter().enumerate() {
            s.push(if hide(base + i) {
                '*'
            } else if (0x20..0x7f).contains(&b) {
                b as char
            } else {
                '.'
            });
        }
        s.push('\n');
    }
    if data.len() > max {
        s.push_str(&format!("… altri {} byte\n", data.len() - max));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_are_hidden() {
        assert_eq!(line("Authorization: Basic dXNlcjpwYXNz"), format!("Authorization: {HIDDEN}"));
        assert_eq!(line("PASS hunter2"), format!("PASS {HIDDEN}"));
        assert_eq!(line("a1 LOGIN bob secret"), format!("a1 LOGIN {HIDDEN}"));
        assert_eq!(line("Request: PASS hunter2"), format!("Request: PASS {HIDDEN}"));
        assert_eq!(line("GET / HTTP/1.1"), "GET / HTTP/1.1");
        let dump = hex_dump(b"Cookie: abc", &[(8, 3)], 64);
        assert!(dump.contains("Cookie: ***") && !dump.contains("abc"));
    }
}
