use std::{path::PathBuf, time::Duration};

use anyhow::{Context as _, Result, anyhow, ensure};
use futures::AsyncWriteExt as _;
use gpui::{App, AppContext as _, FutureExt as _, Task};
use util::command::{Stdio, new_command};

use crate::domain::share::{ShareService, parse_link};

const TIMEOUT: Duration = Duration::from_secs(60);

pub fn find_program(service: ShareService, cx: &App) -> Task<Result<PathBuf>> {
    cx.background_spawn(async move {
        which::which(service.program()).map_err(|_| anyhow!(service.missing_message()))
    })
}

/// Uploads `text` and returns its link. Call it only after the user agreed.
pub fn upload(
    service: ShareService,
    program: PathBuf,
    file_name: String,
    text: String,
    cx: &App,
) -> Task<Result<String>> {
    let timer = cx.background_executor().clone();
    cx.background_spawn(async move {
        run(service, program, file_name, text)
            .with_timeout(TIMEOUT, &timer)
            .await
            .with_context(|| {
                format!(
                    "{} took too long. Check on the website whether the upload finished",
                    service.program()
                )
            })?
    })
}

async fn run(
    service: ShareService,
    program: PathBuf,
    file_name: String,
    text: String,
) -> Result<String> {
    let mut command = new_command(program);
    command
        .args(service.arguments(&file_name))
        // Away from the project, so that its repository doesn't choose where the text goes.
        .current_dir(std::env::temp_dir())
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_PROMPT", "1")
        .env("NO_COLOR", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = command.spawn()?;
    let mut input = child.stdin.take().context("Can't send the text")?;
    // A program that isn't signed in can stop before reading: its own message says more.
    let written = async {
        input.write_all(text.as_bytes()).await?;
        input.close().await
    }
    .await;
    drop(input);
    let output = child.output().await?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    ensure!(
        output.status.success(),
        service.failure_message(&format!("{stderr}\n{stdout}"))
    );
    written.context("Can't send the text")?;
    let link = parse_link(&stdout).or_else(|| parse_link(&stderr));
    Ok(link
        .context("It was created, but the link is missing from the answer")?
        .to_string())
}
