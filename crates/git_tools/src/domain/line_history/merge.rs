use super::Revision;

/// Puts together the commits of a file and the ones that changed the selected lines, newest first.
/// `git log -L` can find commits that the simplified history of the file leaves out: they go right
/// after the newer change of the same lines.
pub fn merge_histories(file: Vec<Revision>, lines: Vec<Revision>) -> Vec<Revision> {
    let mut merged = file;
    let mut next = 0;
    for line in lines {
        let found = merged
            .iter()
            .position(|revision| revision.sha == line.sha);
        match found {
            Some(index) => {
                merged[index] = line;
                next = index + 1;
            }
            None => {
                merged.insert(next, line);
                next += 1;
            }
        }
    }
    merged
}
