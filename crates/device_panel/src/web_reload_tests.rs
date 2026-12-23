use super::*;
use pretty_assertions::assert_eq;

#[test]
fn sends_reloaded_code_to_the_folder_of_the_app() {
    let event = json!({
        "method": "Fetch.requestPaused",
        "params": {
            "requestId": "interception-job-1.0",
            "request": { "url": "http://localhost:8090/packages/shop/main.dart.lib.js?v=1" },
        },
    });
    let reply = redirect(event, "/v3/app/shop").expect("a redirect");
    assert_eq!(
        reply["params"],
        json!({
            "requestId": "interception-job-1.0",
            "url": "http://localhost:8090/v3/app/shop/packages/shop/main.dart.lib.js?v=1",
        })
    );
    assert_eq!(redirect(json!({ "id": 1, "result": {} }), "/shop"), None);
}

#[test]
fn finds_the_page_of_the_app() {
    let pages = serde_json::from_value(json!([
        { "type": "service_worker", "url": "http://localhost:8090/shop/worker.js" },
        { "type": "page", "url": "about:blank", "webSocketDebuggerUrl": "ws://a" },
        { "type": "page", "url": "http://localhost:8090/shop", "webSocketDebuggerUrl": "ws://b" },
    ]))
    .expect("pages");
    let page = find_app_page(pages, "/shop").expect("the app page");
    assert_eq!(page.web_socket_debugger_url.as_deref(), Some("ws://b"));
    assert_eq!(
        watch_command(&page.url).expect("a command")["params"]["patterns"][0]["urlPattern"],
        "http://localhost:8090/packages/*"
    );
}

#[test]
fn reads_the_length_of_an_answer() {
    let head = "HTTP/1.1 200 OK\r\nContent-Length:42\r\nContent-Type:application/json\r\n\r\n";
    assert_eq!(content_length(head).ok(), Some(42));
    assert!(content_length("HTTP/1.1 200 OK\r\n\r\n").is_err());
}
