/// Fields end with NUL, so that the paths of `--name-only -z` can follow them.
pub const LOG_FORMAT: &str = "--format=%x1e%H%x00%an%x00%at%x00%s%x00";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub sha: String,
    pub author: String,
    pub timestamp: i64,
    pub subject: String,
    /// The path the file had in this commit, when Git was asked for it.
    pub path: Option<String>,
}

impl Commit {
    pub fn short_sha(&self) -> &str {
        self.sha.get(..7).unwrap_or(&self.sha)
    }
}

/// Parses the output of `git log` with [`LOG_FORMAT`].
pub fn parse_commits(output: &str) -> Vec<Commit> {
    output.split('\u{1e}').skip(1).filter_map(parse).collect()
}

fn parse(record: &str) -> Option<Commit> {
    let mut fields = record.split('\0');
    Some(Commit {
        sha: fields.next()?.to_string(),
        author: fields.next()?.to_string(),
        timestamp: fields.next()?.parse().ok()?,
        subject: fields.next()?.to_string(),
        path: fields
            .map(|field| field.trim_start_matches('\n'))
            .find(|field| !field.is_empty())
            .map(str::to_string),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_commits_and_renamed_paths() {
        let output = "\u{1e}ce5158e0982cc2a11a83684ef659cf8f24621a61\0Ada\x001797957097\0two\0\0\nb.txt\0\
                      \u{1e}387d0707a239d0df4c191c72ec0bb131184ee496\0Ada\x001797957096\0one: x\0\0\nè a.txt\0";
        let commits = parse_commits(output);
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].short_sha(), "ce5158e");
        assert_eq!(commits[0].timestamp, 1797957097);
        assert_eq!(commits[0].path.as_deref(), Some("b.txt"));
        assert_eq!(commits[1].subject, "one: x");
        assert_eq!(commits[1].path.as_deref(), Some("è a.txt"));
    }

    #[test]
    fn reads_commits_without_paths() {
        let commits = parse_commits("\u{1e}abc\0Ada\x001\0two\0\n\u{1e}def\0Ada\x002\0\0\n");
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].path, None);
        assert_eq!(commits[1].subject, "");
        assert!(parse_commits("").is_empty());
    }
}
