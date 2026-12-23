#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    pub name: String,
    pub url: String,
}

/// Parses `git config -z --get-regexp ^remote\..*\.url$`: unlike `git remote -v`, it gives the
/// address as written, before any `url.insteadOf` rule.
pub fn parse_remotes(output: &str) -> Vec<Remote> {
    let mut remotes: Vec<Remote> = Vec::new();
    for entry in output.split('\0') {
        let Some((key, url)) = entry.split_once('\n') else {
            continue;
        };
        let name = key
            .strip_prefix("remote.")
            .and_then(|key| key.strip_suffix(".url"));
        if let Some(name) = name
            && !remotes.iter().any(|remote| remote.name == name)
        {
            remotes.push(Remote {
                name: name.to_string(),
                url: url.to_string(),
            });
        }
    }
    remotes.sort_by(|left, right| left.name.cmp(&right.name));
    remotes
}

pub fn url_error(url: &str) -> Option<&'static str> {
    if url.is_empty() {
        Some("Enter an address.")
    } else if url.starts_with('-') || url.chars().any(char::is_control) {
        Some("This isn't a valid address.")
    } else {
        None
    }
}

/// Hides user names and tokens that can be part of an address.
pub fn display_url(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let host = rest.split('/').next().unwrap_or(rest);
    match host.rsplit_once('@') {
        Some((user, _)) if user != "git" => format!("{scheme}://***{}", &rest[user.len()..]),
        _ => url.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_remotes() {
        let output = "remote.up.stream.url\ngit@github.com:a/b.git\0remote.origin.url\nhttps://x/y\0\
                      remote.origin.url\nhttps://second\0";
        let remotes = parse_remotes(output);
        assert_eq!(remotes.len(), 2);
        assert_eq!(remotes[0].name, "origin");
        assert_eq!(remotes[0].url, "https://x/y");
        assert_eq!(remotes[1].name, "up.stream");
        assert!(parse_remotes("").is_empty());
    }

    #[test]
    fn hides_credentials() {
        assert_eq!(display_url("https://me:tok@h.io/a"), "https://***@h.io/a");
        assert_eq!(display_url("ssh://git@h.io/a"), "ssh://git@h.io/a");
        assert_eq!(display_url("git@h.io:a/b.git"), "git@h.io:a/b.git");
        assert_eq!(display_url("https://h.io/a@b"), "https://h.io/a@b");
    }
}
