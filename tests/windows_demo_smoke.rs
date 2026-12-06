#![cfg(all(windows, feature = "demo"))]

use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn windows_demo_starts_and_writes_home_png() {
    let directory = tempfile::Builder::new()
        .prefix("auxnote-windows-demo-smoke-")
        .tempdir()
        .expect("create a fresh scratch directory")
        .keep();
    let profile = directory.join("profile");
    let screenshot = directory.join("home.png");
    let log = profile.join("state").join("auxnote.log");
    eprintln!("Windows demo artifacts: {}", directory.display());

    // Demo mode disables Spotify sessions and integrations. Its optional
    // sample artwork still uses HTTP; give only this child a loopback proxy
    // that never forwards requests so the capture does not require internet.
    let blocked_proxy = TcpListener::bind(("127.0.0.1", 0)).expect("reserve a loopback port");
    let proxy = format!("http://{}", blocked_proxy.local_addr().unwrap());
    let stderr = std::fs::File::create_new(directory.join("stderr.txt")).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_spotifast"))
        .current_dir(&directory)
        .args(["--demo", "--demo-data"])
        .arg(&profile)
        .args(["--demo-page", "home", "--demo-shot"])
        .arg(&screenshot)
        .args(["--demo-size", "760x530", "--demo-shot-delay", "1200"])
        .env("HTTP_PROXY", &proxy)
        .env("HTTPS_PROXY", &proxy)
        .env("ALL_PROXY", &proxy)
        .env("NO_PROXY", "")
        .env_remove("RUST_LOG")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(stderr)
        .spawn()
        .expect("launch the executable built by Cargo");

    let deadline = Instant::now() + Duration::from_secs(90);
    let status = loop {
        if let Some(status) = child.try_wait().expect("query the demo process") {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "Windows demo did not exit in 90 seconds; see {}",
                directory.display()
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(
        status.success(),
        "Windows demo exited with {status}; see {}",
        directory.display()
    );
    assert!(
        log.is_file(),
        "missing log in the isolated demo profile: {}",
        log.display()
    );
    let bytes = std::fs::read(&screenshot)
        .unwrap_or_else(|error| panic!("could not read {}: {error}", screenshot.display()));
    let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
        .unwrap_or_else(|error| panic!("invalid PNG at {}: {error}", screenshot.display()))
        .into_rgba8();
    let Some(first) = image.pixels().next() else {
        panic!("the Home screenshot has no pixels");
    };
    assert!(
        image.pixels().any(|pixel| pixel != first),
        "the Home screenshot is blank"
    );
}
