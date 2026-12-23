use std::ops::Range;

use super::{LineChange, Revision};

/// Fields end with NUL. What follows them is the patch, or the path with `--name-only -z`.
pub const HISTORY_FORMAT: &str = "--format=%x1e%H%x00%P%x00%an%x00%at%x00%s%x00%B%x00";

/// Parses `git log -L`, whose patches cover exactly the followed lines. `path` is the current one.
pub fn parse_line_history(output: &str, path: &str) -> Vec<Revision> {
    let mut path = path.to_string();
    let mut revisions = Vec::new();
    // Lines of a patch start with a space or a sign, so only a record starts a line this way.
    for record in output.trim_start_matches('\u{1e}').split("\n\u{1e}") {
        let Some((mut revision, patch)) = parse_fields(record) else {
            continue;
        };
        let Some(change) = parse_patch(patch, &mut path) else {
            continue;
        };
        revision.path = path.clone();
        if let Some(old_path) = &change.old_path {
            path = old_path.clone();
        }
        revision.change = Some(change);
        revisions.push(revision);
    }
    revisions
}

/// Parses `git log -z --follow --name-only`.
pub fn parse_file_history(output: &str, path: &str) -> Vec<Revision> {
    let mut path = path.to_string();
    let mut revisions = Vec::new();
    for record in output.split('\u{1e}') {
        let Some((mut revision, paths)) = parse_fields(record) else {
            continue;
        };
        let mut paths = paths.split('\0').map(|path| path.trim_matches('\n'));
        // Merges don't list files: the name is the one of the newer commit.
        if let Some(found) = paths.find(|path| !path.is_empty()) {
            path = found.to_string();
        }
        revision.path = path.clone();
        revisions.push(revision);
    }
    revisions
}

fn parse_fields(record: &str) -> Option<(Revision, &str)> {
    let mut fields = record.splitn(7, '\0');
    let sha = fields.next()?.to_string();
    let parent = fields.next()?.split(' ').next();
    let revision = Revision {
        sha,
        parent: parent.filter(|sha| !sha.is_empty()).map(str::to_string),
        author: fields.next()?.to_string(),
        timestamp: fields.next()?.parse().ok()?,
        subject: fields.next()?.to_string(),
        message: fields.next()?.trim().to_string(),
        path: String::new(),
        change: None,
    };
    Some((revision, fields.next()?))
}

/// `new_path` is the name known so far, for the names that Git quotes.
fn parse_patch(patch: &str, new_path: &mut String) -> Option<LineChange> {
    let mut is_created = false;
    let mut old_path = None;
    let mut rows: Option<(Range<u32>, Range<u32>)> = None;
    for line in patch.lines() {
        if rows.is_none() && line == "--- /dev/null" {
            is_created = true;
        } else if rows.is_none()
            && let Some(path) = line.strip_prefix("--- a/")
        {
            old_path = Some(clean_path(path));
        } else if rows.is_none()
            && let Some(path) = line.strip_prefix("+++ b/")
        {
            *new_path = clean_path(path);
        } else if let Some((old, new)) = parse_hunk_header(line) {
            rows = Some(match rows {
                Some((all_old, all_new)) => (all_old.start..old.end, all_new.start..new.end),
                None => (old, new),
            });
        }
    }
    let (old_rows, new_rows) = rows?;
    Some(LineChange {
        old_path: (!is_created).then(|| old_path.unwrap_or_else(|| new_path.clone())),
        old_rows,
        new_rows,
    })
}

/// Git adds a tab after names with spaces.
fn clean_path(path: &str) -> String {
    path.trim_end_matches('\t').to_string()
}

/// Reads `@@ -6,2 +6,3 @@`.
fn parse_hunk_header(line: &str) -> Option<(Range<u32>, Range<u32>)> {
    let (old, rest) = line.strip_prefix("@@ -")?.split_once(" +")?;
    let (new, _) = rest.split_once(" @@")?;
    Some((parse_rows(old)?, parse_rows(new)?))
}

fn parse_rows(text: &str) -> Option<Range<u32>> {
    let (start, count) = match text.split_once(',') {
        Some((start, count)) => (start.parse::<u32>().ok()?, count.parse::<u32>().ok()?),
        None => (text.parse().ok()?, 1),
    };
    // An empty range names the line before it.
    let start = if count == 0 {
        start
    } else {
        start.checked_sub(1)?
    };
    Some(start..start + count)
}
