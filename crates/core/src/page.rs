use serde::{Deserialize, Serialize};

/// A web page beside the scenes, such as a chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebPage {
    /// Never used again, because the window remembers the place of each page.
    pub id: u32,
    pub name: String,
    pub address: String,
}

impl WebPage {
    /// `None` if this is no address of a web page. Without a name, the page gets
    /// the one of its server.
    pub fn new(id: u32, name: &str, address: &str) -> Option<Self> {
        let address = address.trim();
        let address = if address.contains("://") {
            address.to_owned()
        } else {
            format!("https://{address}")
        };
        let rest = ["https://", "http://"]
            .iter()
            .find_map(|scheme| address.strip_prefix(scheme))?;
        let server = rest.split(['/', '?', '#']).next()?;
        if server.is_empty() || address.contains(|c: char| c.is_whitespace() || c.is_control()) {
            return None;
        }
        let name = match name.trim() {
            "" => server.trim_start_matches("www."),
            name => name,
        };
        Some(Self {
            id,
            name: name.to_owned(),
            address: address.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completes_addresses_and_names() {
        let page = WebPage::new(1, " ", " www.example.com/chat?a=1 ").unwrap();
        assert_eq!(page.address, "https://www.example.com/chat?a=1");
        assert_eq!(page.name, "example.com");
        let page = WebPage::new(1, "Chat", "http://localhost:8080").unwrap();
        assert_eq!(page.address, "http://localhost:8080");
        assert_eq!(page.name, "Chat");
    }

    #[test]
    fn refuses_what_is_no_web_page() {
        for address in [
            "",
            "https://",
            "file:///etc/passwd",
            "a b.com",
            "https:///x",
        ] {
            assert_eq!(WebPage::new(1, "", address), None, "{address}");
        }
    }
}
