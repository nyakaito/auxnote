# Auxnote

Auxnote 0.0.1 is a Windows fork of [Spotifast](https://github.com/crmne/spotifast/releases/tag/v0.17.3). It uses the original native player interface and adds Discord, Last.fm and a theme pack inside **Settings → Auxnote Extras**. You do not need to launch the companion.

## Get started

- **Layout:** Home puts listening shortcuts and recent plays first. On Windows, Auxnote draws the title bar and window controls inside the main window. The bookmark in the icon rail opens Library on Albums; use **Quick switcher** or `Ctrl+B` for the library drawer. The covers below Liked Songs open your playlists, with pins first. Hover to see a name, or scroll that part of the rail to see more. Queue docks on wider windows and floats above the page on smaller ones.
- **Settings:** The categories sit alongside the controls on wide windows and above them on compact windows. The search field always searches all categories.
- **Playlists and queue:** Drag tracks onto an editable playlist cover to add them. Search the loaded tracks in **Queue → Recent** by title or artist, replay them, or open their albums. Use **Load more** to search older pages. Focus View shows the next item from the current queue; click it to open that same queue.
- **Spotify:** Sign in from the player. Auxnote uses its own data and credential storage. Existing Spotunes and Spotifast data is left in place, not imported automatically.
- **Discord:** Open the Discord desktop app. Create or rename an application to Auxnote in the [Discord Developer Portal](https://discord.com/developers/applications), enter its Application ID in Extras, then save and test. To show the optional image, upload [the supplied artwork](assets/auxnote/icon-dark-256.png) as a Rich Presence asset named `auxnote`.
- **Last.fm:** Create a [Last.fm API account](https://www.last.fm/api/account/create). Enter its key and shared secret, enable scrobbling, select **Connect Last.fm**, approve the request in your browser and finish the connection from Extras. The secret and session go into Windows Credential Manager.
- **Themes:** In **Settings → Appearance → Theme gallery**, try Beach Sunset, Nord Dark, and White adapted from [Dribbblish](https://github.com/spicetify/spicetify-themes/tree/master/Dribbblish), or Mocha adapted from [Catppuccin for Spicetify](https://github.com/catppuccin/spicetify). These use the upstream color schemes with Auxnote-specific readability adjustments, without Spotify CSS, scripts, artwork or layout changes. The five earlier palettes and local custom themes are still available. **Reset to default theme** follows the system again.
- **Mini player:** The legacy Winamp-style mini player is no longer available from the UI or restored on startup. Existing skin files are left untouched. Focus View is still available with **F**.

The gallery also includes **Sleek RosePine** (harbassan's [Sleek](https://github.com/spicetify/spicetify-themes/tree/master/Sleek) and [Rosé Pine](https://rosepinetheme.com/palette)), **Ziro Purple Light** (schnensch0's [Ziro](https://github.com/spicetify/spicetify-themes/tree/master/Ziro)), and **Comfy Mist** (original Auxnote colors inspired by [Comfy](https://github.com/Comfy-Themes/Spicetify), designed by Nyria and maintained by OhItsTom). Sleek and Ziro's community collection is MIT; Comfy's upstream reference is WTFPL-2.0. No upstream CSS, JavaScript, fonts, or artwork are bundled.

**AMOLED** uses true black for the window and panels, with near-black cards and soft mint accents. Find it at the top of **Settings → Appearance → Theme gallery**.

### Native extensions

Find these opt-in controls in **Settings → Integrations → Extensions**:

- **Queue Time** summarizes only the loaded upcoming queue and flags missing track durations. Inspired by [Theblockbuster1](https://github.com/Theblockbuster1/spicetify-extensions).
- **Quick Queue** exposes the existing queue menu from the duration cell of a compact track row, on hover or keyboard focus. **Play next** requires local playback; adding and deduplication follow the normal queue rules. Inspired by [OhItsTom](https://github.com/ohitstom/spicetify-extensions).
- **Music-only Home** hides podcast shelves and non-music entries identified by their content type on Home, without filtering Recents, Library or Search. Inspired by [Hide Podcasts](https://github.com/spicetify/morphe-patches#readme).

Discord and Last.fm are opt-in. When enabled they receive playback metadata from Auxnote while the player is running, including when you close it to the tray. Portable Windows builds with Auxnote's signing key can update from Auxnote's own releases. Ordinary development builds do not check for updates. See [Windows release instructions](RELEASE_WINDOWS.md).

## Lyrics and listening focus

Press **L** for the lyrics panel, **F** for the existing fullscreen cover,
lyrics and player controls, or **Esc** to return. Typing in a text field
does not trigger L or F. Clicking an explicitly timed line seeks there.
Plain text stays still, and manually scrolling pauses automatic following.

Auxnote reads lyrics from local files first, then uses LRCLIB's documented
API with track metadata, not Spotify tokens. Standard LRC follows lines.
A sidecar can also supply explicit Enhanced LRC word markers, for example
`[00:05]<00:05>After <00:06.20>the <00:06.50>rain<00:07>`.
Auxnote does not infer word timings from ordinary lines, parse LRCLIB's
word-timed Lyricsfile format in v0.0.1, or generate romanization. Offline
demos use synthetic verses and never need a lyrics service.

On a word-timed line, unsung words are dimmer and each word brightens over
its supplied time range. Sung words stay bright until the next line.
Timings without an end, and reduced-motion mode, switch at the word start.
The clock beside timed lyrics can move the songtext earlier or later in
250 ms steps. Auxnote remembers the adjustment for that track on this device.

Maintainer builds can enable the official [Spicy Lyrics API](https://developers.spicylyrics.org/docs/reference/get.lyrics)
with `AUXNOTE_SPICY_LYRICS_CLIENT_KEY` set at build time to a publishable
native-client key explicitly configured to accept requests without an Origin
header. Never use a secret key here. This setting is not required from listeners.
For wider distribution first confirm the permitted key or app-template setup
with the provider. The API receives the current Spotify track ID, never a
Spotify token. Credits appear below the lyrics. Auxnote does not write these
responses to disk. Builds without the key, or lookups with no usable match,
continue to use LRCLIB when no local lyrics exist.

Use **Add local bookmark** in a Spotify track or album menu to save it
in **Library → Local bookmarks**. These entries are stored in the Auxnote
profile. They are separate from Spotify Likes and are not synced.

## Spotify beta sign-in

An Auxnote beta build can offer **Sign in with Spotify** without asking invited
testers for a Client ID. Select **Use your own Client ID** if you are not on the
beta allowlist. If you already set up your own Client ID, Auxnote keeps using it.
Spotify's separate browser approval for local playback still applies.
When the browser shows **Back to Auxnote**, you can close the tab. Auxnote
finishes checking the sign-in in the app. The sign-in card's brief entrance
and button motion follow your system's reduced-motion preference.

To enable the beta button in a build:

1. Register an Auxnote app for the Web API in the Spotify Developer Dashboard.
   Add `http://127.0.0.1:8989/login` as a Redirect URI.
2. Add the tester accounts under **Users Management**. The registration owner
   needs Spotify Premium, and Development Mode allows up to five Spotify users.
3. Set `$env:AUXNOTE_SPOTIFY_CLIENT_ID` in the build shell to the app's public
   Client ID, then run the build below. Do not copy the Client Secret. If the
   Client ID is omitted, the build offers the existing manual setup only.

## Build

The Windows preview can be built with a compatible Rust toolchain using:

```powershell
cargo build --locked --no-default-features --features demo
```

On Windows the local Cargo executable is `spotifast.exe`; the preview bundle
ships it as `Auxnote.exe`. The `Usage:` line in `--help` uses that invocation's
filename, while `--version` reports `auxnote <version>` for both.

On a Windows desktop session, verify the CLI and the offline Home screenshot
with `cargo test --locked --no-default-features --features demo --test branding --test windows_demo_smoke -- --nocapture`.
The smoke test launches Cargo's executable and retains its separate temporary
profile, log, and PNG for inspection.

**Settings → Audio** contains the streaming quality, local output, normalization modes, gapless playback, and equalizer. The highest available streaming setting is 320 kbps; the player does not offer lossless Spotify streaming. MilkDrop and Soloist aren't offered in Auxnote builds.

For a self-contained folder, put the executable alongside `auxnote-portable.txt` containing `auxnote-portable-v1`. Player data then lives in `auxnote-data` next to it. When updating an existing portable install, close the app and back up your `auxnote-data` folder before replacing just `Auxnote.exe`.

Spotifast's copyright and MIT license are preserved in [LICENSE](LICENSE).
