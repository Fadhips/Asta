use std::fmt::Write;

pub fn destination(input: &str) -> Result<Option<String>, &'static str> {
    let input = input.trim();
    if input.is_empty() {
        return Ok(None);
    }

    if let Some((scheme, rest)) = input.split_once("://") {
        if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
            if rest.is_empty() || input.contains(char::is_whitespace) {
                return Err("Alamat web tidak valid.");
            }
            return Ok(Some(input.to_owned()));
        }
        if !scheme.contains(char::is_whitespace) {
            return Err("Masukkan alamat HTTP atau HTTPS.");
        }
    }

    if !input.contains(char::is_whitespace) {
        let authority = input.split(['/', '?', '#']).next().unwrap_or_default();
        let host = authority.split(':').next().unwrap_or_default();
        let local_ip = authority.starts_with('[')
            || host
                .parse::<std::net::Ipv4Addr>()
                .is_ok_and(|ip| ip.is_loopback());
        if host.eq_ignore_ascii_case("localhost") || local_ip {
            return Ok(Some(format!("http://{input}")));
        }
        if host.contains('.') && !host.starts_with('.') && !authority.contains('@') {
            return Ok(Some(format!("https://{input}")));
        }
        if input.contains(':') {
            return Err("Masukkan alamat HTTP atau HTTPS.");
        }
    }

    let mut url = String::from("https://html.duckduckgo.com/html/?kd=-1&q=");
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            url.push(char::from(byte));
        } else {
            write!(url, "%{byte:02X}").expect("writing to String cannot fail");
        }
    }
    Ok(Some(url))
}

#[cfg(test)]
mod tests {
    use super::destination;

    #[test]
    fn resolves_web_addresses() {
        for (input, expected) in [
            (" https://example.org/path ", "https://example.org/path"),
            ("example.org:8080/?a=b", "https://example.org:8080/?a=b"),
            ("localhost:8000", "http://localhost:8000"),
            ("127.0.0.1:8000", "http://127.0.0.1:8000"),
            ("[::1]:8000", "http://[::1]:8000"),
        ] {
            assert_eq!(destination(input).unwrap().as_deref(), Some(expected));
        }
    }

    #[test]
    fn encodes_search_and_rejects_other_schemes() {
        assert_eq!(
            destination("kopi & café").unwrap().as_deref(),
            Some("https://html.duckduckgo.com/html/?kd=-1&q=kopi%20%26%20caf%C3%A9")
        );
        assert_eq!(destination("   "), Ok(None));
        assert!(destination("file:///etc/hosts").is_err());
        assert!(destination("javascript:void(0)").is_err());
    }
}
