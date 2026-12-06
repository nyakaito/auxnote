# Auxnote privacy

Auxnote is a Windows desktop app. The Auxnote project does not operate a server for your account, library, lyrics, or playback. The app talks directly to the services listed below. The GitHub project page does not add analytics or advertising scripts.

## On your computer

Auxnote keeps preferences, cached metadata and artwork, local bookmarks, skip rules, and diagnostic logs in its local profile. Portable builds keep their profile alongside the executable. Treat the profile and logs as private: they can contain listening information and local paths. Don't attach either to a public issue without reviewing and redacting them first. Account credentials use the app's local credential storage. Spotify sign-in opens in your browser; you enter your password on Spotify, not in Auxnote.

## Services the app contacts

| Service | When and why |
| --- | --- |
| Spotify | When you sign in and use the app, Spotify receives authorization and the requests needed for your library, search, artwork, and playback. The app uses your saved Spotify authorization to make those requests. |
| LRCLIB | When Auxnote looks up lyrics there, it sends track information such as title, artist, album and duration. It does not send your Spotify token. |
| Spicy Lyrics | Only in builds configured for the official provider. Auxnote sends a track identifier and the provider authorization for lyrics, not your Spotify credentials. |
| Last.fm | If you connect and enable scrobbling, Auxnote sends listening activity and uses your Last.fm session to submit it. |
| Discord | If enabled, Auxnote shares current track information with the running Discord app for Rich Presence. Discord controls who can see that activity. |
| GitHub | Signed update builds can check the Auxnote repository for releases and download an update. These requests do not include Spotify credentials or listening history. |

Sign out in Auxnote to disconnect Spotify. You can also revoke access in your [Spotify account settings](https://www.spotify.com/account/apps/). Turn off Rich Presence or scrobbling in Settings to stop sharing future playback with those services. Disabling an integration does not delete data previously sent to that service.

For project questions, use the [Auxnote repository](https://github.com/nyakaito/auxnote). Never post tokens, credentials, or unredacted profile data in an issue.
