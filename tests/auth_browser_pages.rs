use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

async fn request(address: std::net::SocketAddr, path: &str) -> String {
    let mut browser = TcpStream::connect(address).await.unwrap();
    browser
        .write_all(format!("GET {path} HTTP/1.1\r\nHost: {address}\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut response = String::new();
    browser.read_to_string(&mut response).await.unwrap();
    response
}

#[tokio::test]
async fn browser_callback_uses_auxnote_branding_without_echoing_credentials() {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let address = listener.local_addr().unwrap();
        let (_cancel, watch) = watch::channel(false);
        let waiter = tokio::spawn(spotifast::auth::wait_for_code_on_listener(
            listener, "test-state", watch,
        ));

        let failure = request(address, "/login?error=test-private-error").await;
        let success = request(address, "/login?state=test-state&code=test-private-code").await;
        assert_eq!(waiter.await.unwrap().unwrap(), "test-private-code");
        for (response, status, result) in [
            (failure, "400 Bad Request", "retry"),
            (success, "200 OK", "received"),
        ] {
            let (headers, page) = response.split_once("\r\n\r\n").unwrap();
            assert!(headers.starts_with(&format!("HTTP/1.1 {status}\r\n")));
            assert!(headers.contains("Cache-Control: no-store"));
            assert!(headers.contains("Referrer-Policy: no-referrer"));
            assert!(headers.contains(&format!("Content-Length: {}", page.len())));
            assert!(page.contains("Auxnote</title>"));
            assert!(page.contains("data:image/png;base64,"));
            assert!(page.contains(&format!("data-result=\"{result}\"")));
            assert!(!page.contains("Spotifast"));
            assert!(!page.contains("test-private-"));
            assert!(!page.contains("<script"));
            assert!(!page.contains("{{"));

            if let Some(directory) = std::env::var_os("AUXNOTE_CALLBACK_QA_DIR") {
                use std::io::Write;
                let path = std::path::PathBuf::from(directory).join(format!("{result}.html"));
                std::fs::File::create_new(path)
                    .unwrap()
                    .write_all(page.as_bytes())
                    .unwrap();
            }
        }
    })
    .await
    .expect("local callback pages did not finish in time");
}
