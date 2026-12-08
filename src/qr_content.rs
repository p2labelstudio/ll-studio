//! What a QR code (or Data Matrix, Aztec) says when a phone scans it: a web address, a Wi-Fi
//! network to join, a contact to save, an email, text message, phone call or map location. Each
//! is a plain string in the format phones understand; the label editors build it from a form.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QrContent {
    Url { url: String },
    Wifi { ssid: String, password: String, security: String, hidden: bool },
    Contact { name: String, company: String, phone: String, email: String, website: String, address: String },
    Email { to: String, subject: String, body: String },
    Sms { number: String, message: String },
    Phone { number: String },
    Location { latitude: f64, longitude: f64 },
}

/// Wi-Fi and contact fields escape these with a backslash.
fn escape(s: &str, special: &[char]) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if special.contains(&c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Percent-encoding for mailto and sms bodies.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn number(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect()
}

impl QrContent {
    /// The string the code holds, or what is missing.
    pub fn text(&self) -> Result<String, String> {
        Ok(match self {
            Self::Url { url } => {
                let u = url.trim();
                if u.is_empty() {
                    return Err("Enter a web address".into());
                }
                if u.contains("://") { u.to_string() } else { format!("https://{u}") }
            }
            Self::Wifi { ssid, password, security, hidden } => {
                if ssid.trim().is_empty() {
                    return Err("Enter the network name".into());
                }
                let sec = match security.to_uppercase().as_str() {
                    "WEP" => "WEP",
                    "NONE" | "NOPASS" | "" if password.is_empty() => "nopass",
                    _ => "WPA",
                };
                let sp = ['\\', ';', ',', ':', '"'];
                let mut s = format!("WIFI:T:{sec};S:{};", escape(ssid, &sp));
                if sec != "nopass" {
                    s.push_str(&format!("P:{};", escape(password, &sp)));
                }
                if *hidden {
                    s.push_str("H:true;");
                }
                s.push(';');
                s
            }
            Self::Contact { name, company, phone, email, website, address } => {
                if name.trim().is_empty() && company.trim().is_empty() {
                    return Err("Enter a name or a company".into());
                }
                let sp = ['\\', ';', ','];
                let mut lines = vec!["BEGIN:VCARD".to_string(), "VERSION:3.0".to_string()];
                lines.push(format!("N:{};;;;", escape(name.trim(), &sp)));
                lines.push(format!("FN:{}", escape(if name.trim().is_empty() { company.trim() } else { name.trim() }, &sp)));
                if !company.trim().is_empty() {
                    lines.push(format!("ORG:{}", escape(company.trim(), &sp)));
                }
                if !phone.trim().is_empty() {
                    lines.push(format!("TEL:{}", number(phone)));
                }
                if !email.trim().is_empty() {
                    lines.push(format!("EMAIL:{}", email.trim()));
                }
                if !website.trim().is_empty() {
                    lines.push(format!("URL:{}", website.trim()));
                }
                if !address.trim().is_empty() {
                    lines.push(format!("ADR:;;{};;;;", escape(address.trim(), &sp)));
                }
                lines.push("END:VCARD".into());
                lines.join("\n")
            }
            Self::Email { to, subject, body } => {
                if !to.contains('@') {
                    return Err("Enter an email address".into());
                }
                let mut q = Vec::new();
                if !subject.is_empty() {
                    q.push(format!("subject={}", encode(subject)));
                }
                if !body.is_empty() {
                    q.push(format!("body={}", encode(body)));
                }
                format!("mailto:{}{}{}", to.trim(), if q.is_empty() { "" } else { "?" }, q.join("&"))
            }
            Self::Sms { number: n, message } => {
                if number(n).is_empty() {
                    return Err("Enter a phone number".into());
                }
                if message.is_empty() { format!("sms:{}", number(n)) } else { format!("sms:{}?body={}", number(n), encode(message)) }
            }
            Self::Phone { number: n } => {
                if number(n).is_empty() {
                    return Err("Enter a phone number".into());
                }
                format!("tel:{}", number(n))
            }
            Self::Location { latitude, longitude } => {
                if !(-90.0..=90.0).contains(latitude) || !(-180.0..=180.0).contains(longitude) {
                    return Err("Latitude is -90 to 90 and longitude -180 to 180".into());
                }
                format!("geo:{latitude},{longitude}")
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wifi_escapes_and_drops_the_password_for_open_networks() {
        let w = QrContent::Wifi { ssid: "Shop;Net".into(), password: "a:b".into(), security: "WPA".into(), hidden: false };
        assert_eq!(w.text().unwrap(), r"WIFI:T:WPA;S:Shop\;Net;P:a\:b;;");
        let open = QrContent::Wifi { ssid: "Guest".into(), password: String::new(), security: "none".into(), hidden: true };
        assert_eq!(open.text().unwrap(), "WIFI:T:nopass;S:Guest;H:true;;");
    }

    #[test]
    fn contact_email_sms_location() {
        let c = QrContent::Contact { name: "Ravi Kumar".into(), company: "Kiran Stores".into(), phone: "+91 98300 12345".into(), email: "ravi@example.com".into(), website: String::new(), address: String::new() };
        let t = c.text().unwrap();
        assert!(t.contains("FN:Ravi Kumar") && t.contains("TEL:+919830012345") && t.ends_with("END:VCARD"));
        let e = QrContent::Email { to: "a@b.co".into(), subject: "Order 12".into(), body: String::new() };
        assert_eq!(e.text().unwrap(), "mailto:a@b.co?subject=Order%2012");
        assert_eq!(QrContent::Sms { number: "123".into(), message: "Hi there".into() }.text().unwrap(), "sms:123?body=Hi%20there");
        assert_eq!(QrContent::Location { latitude: 22.57, longitude: 88.36 }.text().unwrap(), "geo:22.57,88.36");
        assert!(QrContent::Url { url: "p2label.com".into() }.text().unwrap().starts_with("https://"));
        assert!(QrContent::Phone { number: "".into() }.text().is_err());
    }
}
