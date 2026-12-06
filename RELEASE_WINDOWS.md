# Auxnote Windows release checklist

The public source repository and the Spotify backend have separate access rules. Making the source public does not allow everyone to sign in through an Auxnote Development Mode client ID, or restore catalog sections Spotify does not grant. See Spotify's [quota modes](https://developer.spotify.com/documentation/web-api/concepts/quota-modes) and [Development Mode migration guide](https://developer.spotify.com/documentation/web-api/tutorials/february-2026-migration-guide). Do not advertise complete Spotify feature parity.

## Prepare a signed release

1. Review the files in the new Auxnote checkout before its first commit. Keep profiles, credentials, private signing keys, build output, and QA screenshots out. Keep the upstream MIT notices in LICENSE. The included candidate workflow has read-only repository access; it does not create tags or releases.
2. Create and back up a dedicated Ed25519 signing key outside the checkout. Never commit or share the private key. Set the repository variable `AUXNOTE_UPDATE_PUBLIC_KEY` to the 64 hex digits of the raw 32-byte public key, not PEM and not the Spotifast key. The packed executable embeds only this public key. If needed, set `AUXNOTE_SPOTIFY_CLIENT_ID` to the published client ID for invited testers, never a secret.
3. Run **Auxnote Windows release candidate**. Download its workflow artifact and verify the checksum locally. This job builds the Windows x64 portable archive for the Cargo version and produces the unsigned manifest.
4. On the trusted signing machine, sign the exact manifest bytes with your Auxnote Ed25519 private key. With Node.js:

   ```powershell
   node ./packaging/sign-auxnote-checksums.mjs C:\path\outside\the\repo\auxnote-signing.pem C:\path\to\candidate\checksums.txt
   ```

   The signature must be raw, 64 bytes. Don't re-encode or edit the manifest after signing.
5. Inspect and manually attach the archive, `checksums.txt`, and `checksums.txt.sig` to a matching stable release tag, such as `v0.0.1`, in `nyakaito/auxnote`. Future versions must be newer than the running version. Portable copies must be extracted with their `auxnote-portable.txt` marker beside `Auxnote.exe`.
6. Before calling automatic updates verified, test two signed versions using disposable portable profiles, including acceptance, invalid signature refusal, restart, and retained settings. A local demo build without the dedicated key cannot auto-update. Nothing in repository visibility alone starts an update.

## Local candidate

With the same public key configured in the build shell, build a release binary and pass it to `packaging/new-auxnote-release.ps1 -Executable <exe> -OutputDirectory <new directory>`. The script only packages files and writes the checksum. It does not sign, publish, or overwrite existing outputs.

## Publish the project page

In GitHub **Settings → Pages**, select **GitHub Actions** as the source, then run **Auxnote GitHub Pages** from `main`. The workflow publishes only `site/`; `docs/` is the inherited Spotifast reference and is not the Auxnote site. Check the published setup and privacy links and the Releases link after publishing the Windows download.
