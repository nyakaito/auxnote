//! What the previous release's updater relies on from a new binary: the
//! update flags are taken out before the argument parser sees them, and
//! `--apply-update` makes the process the helper before anything else runs.

use std::process::Command;

/// Run the production verifier against a simulated signed release, with
/// an offline test-only public key, and never invoke the installer.
#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn auxnote_verifies_only_its_own_signed_windows_release() {
    use fastframe_update::{Release, Request, Response, Transport, Updater};
    use std::io::Cursor;

    const KEY: &str = "c7bed465c89896a6de26aac0d8da2994e8ce1967b00c44f7d5e087f958fdedfa";
    const ZIP: &str = "auxnote-v0.0.2-x86_64-pc-windows-msvc.zip";
    const DOWNLOAD: &str = "https://github.com/nyakaito/auxnote/releases/download/v0.0.2/";
    const SIGNATURE: [u8; 64] = [
        43, 155, 91, 136, 91, 90, 152, 189, 202, 33, 13, 167, 168, 108, 241, 244,
        175, 95, 252, 83, 89, 173, 173, 251, 89, 2, 35, 70, 99, 89, 121, 222,
        184, 51, 169, 3, 47, 52, 95, 165, 123, 213, 91, 134, 35, 100, 252, 46,
        217, 3, 78, 99, 4, 190, 52, 65, 198, 106, 225, 116, 46, 122, 45, 15,
    ];

    struct Fixture {
        bad_signature: bool,
        wrong_repository: bool,
    }

    impl Transport for Fixture {
        fn get(&self, request: &Request<'_>) -> anyhow::Result<Response> {
            let manifest = format!("{}  {ZIP}\n", "a".repeat(64));
            let body = if request.url.starts_with("https://api.github.com/repos/nyakaito/auxnote/releases/") {
                let mut assets = Vec::new();
                for name in [ZIP, "checksums.txt", "checksums.txt.sig"] {
                    let base = if self.wrong_repository && name == ZIP {
                        "https://github.com/crmne/spotifast/releases/download/v0.0.2/"
                    } else {
                        DOWNLOAD
                    };
                    let size = if name == "checksums.txt" { manifest.len() } else { 64 };
                    assets.push(serde_json::json!({
                        "name": name, "size": size, "browser_download_url": format!("{base}{name}")
                    }));
                }
                serde_json::to_vec(&serde_json::json!({
                    "tag_name": "v0.0.2", "html_url": "https://github.com/nyakaito/auxnote/releases/tag/v0.0.2",
                    "assets": assets, "draft": false, "prerelease": false
                }))?
            } else if request.url == format!("{DOWNLOAD}checksums.txt") {
                manifest.into_bytes()
            } else if request.url == format!("{DOWNLOAD}checksums.txt.sig") {
                let mut signature = SIGNATURE;
                signature[0] ^= u8::from(self.bad_signature);
                signature.to_vec()
            } else {
                anyhow::bail!("unexpected fixture request: {}", request.url);
            };
            Ok(Response::ok(Cursor::new(body)))
        }
    }

    let release = Release {
        version: "0.0.2".into(),
        url: "https://github.com/nyakaito/auxnote/releases/tag/v0.0.2".into(),
        published_at: None,
    };
    for (bad_signature, wrong_repository) in [(false, false), (true, false), (false, true)] {
        let config = fastframe_update::UpdateConfig {
            publisher_key: Some(KEY),
            ..spotifast::updates::CONFIG
        };
        let verified = Updater::new(config, Fixture { bad_signature, wrong_repository }).verify(&release);
        assert_eq!(verified.is_ok(), !bad_signature && !wrong_repository, "{verified:?}");
    }
}

/// An update relaunch passes `--update-receipt` (or `--update-error`)
/// alongside the app's own arguments. The command must accept them, which
/// it only does if the flags are intercepted before clap parses the rest;
/// `--version` also answers `<command> <version>`, as old helpers check.
#[test]
fn update_flags_are_intercepted_before_the_arguments_are_parsed() {
    for flags in [
        [
            "--update-receipt",
            "/missing/.spotifast-update-0000000000000000/handoff.json",
        ],
        [
            "--update-error",
            "The update could not start. The previous version has been restored.",
        ],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_spotifast"))
            .args(flags)
            .arg("--version")
            .output()
            .unwrap();
        assert!(output.status.success(), "{flags:?}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            format!("auxnote {}", env!("CARGO_PKG_VERSION"))
        );
    }
}

/// `--apply-update <job>` runs the helper and exits before the app starts:
/// a missing job fails with a message on standard error and exit code 1,
/// and no log file or profile is touched (the environment points them at a
/// scratch folder that must stay empty).
#[test]
fn apply_update_runs_the_helper_before_the_app() {
    let scratch = std::env::temp_dir().join(format!(
        "spotifast-apply-update-{:016x}",
        rand::random::<u64>()
    ));
    std::fs::create_dir(&scratch).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_spotifast"))
        .arg("--apply-update")
        .arg(scratch.join("missing-job.json"))
        .env("HOME", &scratch)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env("XDG_STATE_HOME", scratch.join("state"))
        .env("XDG_CACHE_HOME", scratch.join("cache"))
        .env("XDG_DATA_HOME", scratch.join("data"))
        .env("APPDATA", scratch.join("appdata"))
        .env("LOCALAPPDATA", scratch.join("localappdata"))
        .output()
        .unwrap();
    let left = std::fs::read_dir(&scratch).unwrap().count();
    std::fs::remove_dir_all(&scratch).unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(!output.stderr.is_empty(), "the helper explains its failure");
    assert_eq!(left, 0, "the helper must not start the app");
}
