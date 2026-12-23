use std::{path::Path, sync::Arc};

use fs::Fs;

/// The folder that `web/index.html` serves the app from, such as `/v3/app/shop`, when the page
/// sets one itself.
pub async fn web_base(app_root: &Path, fs: &Arc<dyn Fs>) -> Option<String> {
    let index = fs.load(&app_root.join("web/index.html")).await.ok()?;
    parse_base(&index)
}

fn parse_base(html: &str) -> Option<String> {
    let (_, tag) = html.split_once("<base ")?;
    let (_, value) = tag.split('>').next()?.split_once("href=")?;
    subfolder(value.split(['"', '\'']).nth(1)?)
}

/// The folder asked for with `--base-href`, for the pages that leave the choice to Flutter.
pub(crate) fn base_from_args(args: &[String]) -> Option<String> {
    let index = args.iter().position(|arg| arg.starts_with("--base-href"))?;
    let base = match args[index].split_once('=') {
        Some((_, base)) => base,
        None => args.get(index + 1)?,
    };
    subfolder(base)
}

fn subfolder(base: &str) -> Option<String> {
    let base = base.trim_end_matches('/');
    base.starts_with('/').then(|| base.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn finds_apps_served_from_a_subfolder() {
        for (html, base) in [
            (
                "<head>\n  <base href=\"/v3/app/shop/\">\n</head>",
                Some("/v3/app/shop"),
            ),
            ("<base target='_self' href='/shop/' />", Some("/shop")),
            ("<base href=\"$FLUTTER_BASE_HREF\">", None),
            ("<base href=\"/\">", None),
            ("<head></head>", None),
        ] {
            assert_eq!(parse_base(html).as_deref(), base, "{html}");
        }
    }

    #[test]
    fn reads_the_base_of_a_configuration() {
        let base = |args: &[&str]| {
            base_from_args(&args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>())
        };
        assert_eq!(base(&["run", "--base-href=/shop/"]).as_deref(), Some("/shop"));
        assert_eq!(base(&["--base-href", "/shop/"]).as_deref(), Some("/shop"));
        assert_eq!(base(&["--base-href"]), None);
        assert_eq!(base(&["--base-href=/"]), None);
    }
}
