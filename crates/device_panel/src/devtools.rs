/// The pages of Flutter DevTools worth a shortcut, as (label, path).
pub const PAGES: [(&str, &str); 6] = [
    ("Inspector", "inspector"),
    ("Performance", "performance"),
    ("CPU", "cpu-profiler"),
    ("Memory", "memory"),
    ("Network", "network"),
    ("Logging", "logging"),
];

/// Overlays that `flutter run` toggles when it receives a key, as (label, key).
pub const TOGGLES: [(&str, &str); 4] = [
    ("Select Widget", "i"),
    ("Debug Paint", "p"),
    ("Performance Overlay", "P"),
    ("Dark Mode", "b"),
];

/// Finds the most recent DevTools address in the output of `flutter run`.
pub fn find_url(output: &str) -> Option<String> {
    let start = output.rfind("DevTools debugger and profiler")?;
    let rest = &output[start..];
    let rest = &rest[rest.find("http")?..];
    let url = rest.split_whitespace().next()?;
    url.contains("uri=").then(|| url.to_string())
}

pub fn page_url(url: &str, page: &str) -> Option<String> {
    let (base, query) = url.split_once('?')?;
    Some(format!("{}/{page}?{query}", base.trim_end_matches('/')))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTPUT: &str = "A Dart VM Service on Chrome is available at: http://127.0.0.1:5/a=\n\
        The Flutter DevTools debugger and profiler on Chrome is available at: \
        http://127.0.0.1:5/a=/devtools/?uri=ws://127.0.0.1:5/a=/ws\nDone";

    #[test]
    fn builds_page_urls_from_the_run_output() {
        let url = find_url(OUTPUT).expect("url");
        assert_eq!(
            page_url(&url, "memory").as_deref(),
            Some("http://127.0.0.1:5/a=/devtools/memory?uri=ws://127.0.0.1:5/a=/ws")
        );
        assert_eq!(find_url("Launching lib/main.dart on Chrome"), None);
    }
}
