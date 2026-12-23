use std::{
    net::{Ipv4Addr, TcpListener},
    time::Duration,
};

use anyhow::{Context as _, Result};
use async_tungstenite::{client_async, tungstenite::Message};
use futures::{AsyncReadExt as _, AsyncWriteExt as _, StreamExt as _};
use gpui::BackgroundExecutor;
use serde::Deserialize;
use serde_json::{Value, json};
use smol::net::TcpStream;
use url::Url;

pub(crate) const DEBUG_PORT_FLAG: &str = "--web-browser-debug-port";
const CONNECT_INTERVAL: Duration = Duration::from_millis(500);
/// Large apps take minutes to compile before the page opens.
const MAX_CONNECT_ATTEMPTS: usize = 1200;

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Page {
    #[serde(rename = "type")]
    kind: String,
    url: String,
    web_socket_debugger_url: Option<String>,
}

pub(crate) fn free_port() -> Result<u16> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    Ok(listener.local_addr()?.port())
}

/// Flutter asks for the reloaded code at the root of the server even when the app lives in `base`.
/// The request fails and the reload never ends, so the browser is told where the code really is.
pub(crate) async fn redirect_reloads(
    port: u16,
    base: String,
    executor: BackgroundExecutor,
) -> Result<()> {
    let mut attempts = 0;
    let page = loop {
        if let Ok(pages) = list_pages(port).await
            && let Some(page) = find_app_page(pages, &base)
        {
            break page;
        }
        attempts += 1;
        anyhow::ensure!(attempts < MAX_CONNECT_ATTEMPTS, "the app page never opened");
        executor.timer(CONNECT_INTERVAL).await;
    };
    let socket_url = page.web_socket_debugger_url.context("page can't be debugged")?;
    let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
    let (mut socket, _) = client_async(socket_url, stream).await?;
    socket.send(text(watch_command(&page.url)?)).await?;
    while let Some(message) = socket.next().await {
        if let Message::Text(message) = message?
            && let Some(reply) = redirect(serde_json::from_str(&message)?, &base)
        {
            socket.send(text(reply)).await?;
        }
    }
    Ok(())
}

fn text(command: Value) -> Message {
    Message::Text(command.to_string().into())
}

async fn list_pages(port: u16) -> Result<Vec<Page>> {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
    let request = format!("GET /json/list HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n");
    stream.write_all(request.as_bytes()).await?;
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        stream.read_exact(&mut byte).await?;
        head.extend(byte);
    }
    let mut body = vec![0; content_length(&String::from_utf8_lossy(&head))?];
    stream.read_exact(&mut body).await?;
    Ok(serde_json::from_slice(&body)?)
}

fn content_length(head: &str) -> Result<usize> {
    head.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, length)| length.trim().parse().ok())
        .context("the browser didn't say how long its answer is")
}

fn find_app_page(pages: Vec<Page>, base: &str) -> Option<Page> {
    pages.into_iter().find(|page| {
        page.kind == "page" && Url::parse(&page.url).is_ok_and(|url| url.path().starts_with(base))
    })
}

/// Only the misplaced requests are intercepted: the rest of the app loads at full speed.
fn watch_command(page_url: &str) -> Result<Value> {
    let origin = Url::parse(page_url)?.origin().ascii_serialization();
    let patterns = ["packages/*", "web_entrypoint*"]
        .map(|path| json!({ "urlPattern": format!("{origin}/{path}") }));
    Ok(json!({ "id": 1, "method": "Fetch.enable", "params": { "patterns": patterns } }))
}

/// The browser keeps showing Flutter the address it asked for, which is the one it waits for.
fn redirect(event: Value, base: &str) -> Option<Value> {
    if event.get("method")?.as_str()? != "Fetch.requestPaused" {
        return None;
    }
    let params = event.get("params")?;
    let mut url = Url::parse(params.get("request")?.get("url")?.as_str()?).ok()?;
    url.set_path(&format!("{base}{}", url.path()));
    Some(json!({
        "id": 2,
        "method": "Fetch.continueRequest",
        "params": { "requestId": params.get("requestId")?, "url": url.as_str() },
    }))
}

#[cfg(test)]
#[path = "web_reload_tests.rs"]
mod tests;
