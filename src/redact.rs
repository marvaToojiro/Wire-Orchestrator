// SPDX-License-Identifier: GPL-2.0-or-later
//! Credentials seen on the wire are hidden before they reach the model: HTTP Authorization,
//! Cookie and Set-Cookie values, PASS/AUTH/LOGIN lines of mail and FTP, and the values of
//! password, token and secret keys in forms, query strings and JSON, in packet trees, bytes,
//! packet lists and followed streams.

pub const HIDDEN: &str = "[nascosto]";

/// Key names whose values are credentials (matched inside longer names too: `access_token`,
/// `client_secret`, `passwordConfirm`).
const SECRET_KEYS: [&str; 8] = ["password", "passwd", "pwd", "secret", "token", "api_key", "apikey", "api-key"];

fn key_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-' || c == b'.'
}

/// Whether a key's name says its value is a credential.
pub fn secret_key(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    SECRET_KEYS.iter().any(|k| n.contains(k))
}

/// Field names whose values are credentials.
pub fn secret_field(abbr: &str, text: &str) -> bool {
    matches!(abbr, "http.authorization" | "http.cookie" | "http.set_cookie" | "http.proxy_authorization" | "http.cookie_pair" | "http2.headers.authorization" | "http2.headers.cookie")
        || (matches!(abbr, "json.member" | "json.key" | "urlencoded-form.key") && secret_key(text))
        || secret_text(text)
}

/// `key=value`, `key: value` and `"key": "value"` pairs whose key is a credential's name, with
/// the value hidden: form bodies, query strings, JSON, Wireshark's `Form item: "k" = "v"`.
pub fn pairs(t: &str) -> String {
    let b = t.as_bytes();
    let lower = t.to_ascii_lowercase();
    let mut out = String::with_capacity(t.len());
    let mut copied = 0usize;
    let mut i = 0usize;
    while i < b.len() {
        let Some(k) = SECRET_KEYS.iter().find(|k| lower[i..].starts_with(*k)) else {
            i += 1;
            while i < b.len() && !t.is_char_boundary(i) {
                i += 1;
            }
            continue;
        };
        // The end of the whole key name, then: closing quote, spaces, `=` or `:`, spaces, quote.
        let mut j = i + k.len();
        while j < b.len() && key_char(b[j]) {
            j += 1;
        }
        let mut p = j;
        if p < b.len() && (b[p] == b'"' || b[p] == b'\'') {
            p += 1;
        }
        while p < b.len() && b[p] == b' ' {
            p += 1;
        }
        if p >= b.len() || (b[p] != b'=' && b[p] != b':') {
            i = j.max(i + 1);
            continue;
        }
        p += 1;
        while p < b.len() && b[p] == b' ' {
            p += 1;
        }
        let quote = if p < b.len() && (b[p] == b'"' || b[p] == b'\'') { Some(b[p]) } else { None };
        let start = if quote.is_some() { p + 1 } else { p };
        let mut end = start;
        match quote {
            Some(q) => {
                while end < b.len() && b[end] != q {
                    end += if b[end] == b'\\' && end + 1 < b.len() { 2 } else { 1 };
                }
                end = end.min(b.len());
            }
            None => {
                while end < b.len() && !matches!(b[end], b'&' | b';' | b',' | b' ' | b'\t' | b'}' | b')' | b'"' | b'\r' | b'\n') {
                    end += 1;
                }
            }
        }
        if end > start && &t[start..end] != HIDDEN {
            out.push_str(&t[copied..start]);
            out.push_str(HIDDEN);
            copied = end;
        }
        i = end.max(j);
    }
    out.push_str(&t[copied..]);
    out
}

/// Fields whose whole value is a credential, or the material to recover one off line.
const SECRET_FIELDS: [&str; 12] = ["telnet.data", "imap.request.password", "pop.request.data", "http.authbasic", "http2.headers.set_cookie", "snmp.community", "ldap.simple", "kerberos.cipher", "ntlmssp.auth.ntresponse", "ntlmssp.auth.lmresponse", "ntlmssp.ntlmserverchallenge", "smtp.auth.username"];

/// Commands of mail and file transfer whose argument is a credential.
pub fn secret_command(cmd: &str) -> bool {
    matches!(cmd.trim().to_ascii_uppercase().as_str(), "PASS" | "ACCT" | "AUTH" | "APOP")
}

/// The value of one field as the model may see it (wire_fields): hidden when the field carries
/// a credential by its name, otherwise cleaned like any line of packet text.
pub fn field_value(abbr: &str, value: &str) -> String {
    if value.trim().is_empty() {
        return String::new();
    }
    let a = abbr.to_ascii_lowercase();
    let last = a.rsplit('.').next().unwrap_or("");
    if SECRET_FIELDS.contains(&a.as_str()) || a.starts_with("ntlmssp.ntlmv2_response") || secret_key(last) || secret_field(&a, value) {
        return HIDDEN.to_owned();
    }
    // Raw bytes (tcp.payload, data.data…) are text in disguise: hidden whole when the text
    // they spell carries a credential.
    if let Some(text) = hex_text(value) {
        if text.lines().any(|l| secret_text(l) || l.contains("PASS ") || pairs(l) != l) {
            return HIDDEN.to_owned();
        }
    }
    line(value)
}

/// The text a long run of hexadecimal digits spells, if the value is one.
fn hex_text(value: &str) -> Option<String> {
    let digits: Vec<u8> = value.bytes().filter(|c| *c != b':' && *c != b' ').collect();
    if digits.len() < 16 || digits.len() % 2 != 0 || !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let bytes: Vec<u8> = digits.chunks(2).filter_map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()).collect();
    Some(String::from_utf8_lossy(&bytes).into_owned())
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
        return pairs(t);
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

    #[test]
    fn form_and_json_credentials_are_hidden() {
        assert_eq!(line("user=bob&password=hunter2&next=/home"), format!("user=bob&password={HIDDEN}&next=/home"));
        assert_eq!(line("Form item: \"password\" = \"hunter2\""), format!("Form item: \"password\" = \"{HIDDEN}\""));
        assert_eq!(line("{\"user\":\"bob\",\"access_token\": \"abc.def\",\"n\":1}"), format!("{{\"user\":\"bob\",\"access_token\": \"{HIDDEN}\",\"n\":1}}"));
        assert_eq!(line("GET /cb?api_key=K123&x=1 HTTP/1.1"), format!("GET /cb?api_key={HIDDEN}&x=1 HTTP/1.1"));
        assert_eq!(line("client_secret: s3cr3t"), format!("client_secret: {HIDDEN}"));
        assert_eq!(line("{\"pwd\":\"a\\\"b\",\"k\":2}"), format!("{{\"pwd\":\"{HIDDEN}\",\"k\":2}}"));
        // Words that only look like keys, and text with no pair, stay as they are.
        assert_eq!(line("Token Ring frame"), "Token Ring frame");
        assert_eq!(line("Segreto è la parola: città"), "Segreto è la parola: città");
        assert_eq!(line("password="), "password=");
        assert!(secret_field("json.member", "Member: password") && !secret_field("json.member", "Member: user"));
    }
}
