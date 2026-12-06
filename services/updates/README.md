# Golden releases and in-app updates

Tooling for version numbers, update feeds and their AWS hosting. Tests: `node --test` in this folder (CI runs them).

## Version numbers (`version.mjs`)

- A version release (tag `v0.2.0`, or the App workflow run by hand with `release_version`) builds exactly that number.
- Every other build is a nightly, numbered `<next minor>.0-<workflow run>`, for example `0.2.0-561` after `v0.1.0`.
  Nightlies always sort above the stable release they follow and below the next one, so a stable update feed can
  never offer one. The prerelease part is digits only because Windows installers accept nothing else (max 65535).
- Until v0.1.0 nightlies were `0.1.<run>`. Those sort below every new nightly, so they upgrade cleanly.

## Hosting (`template.yaml`)

The AWS setup keys live in howardcrow3/highturtle, so run **Golden update hosting setup (AWS, run by hand)** from
highturtle's Actions tab. It deploys this template as stack `golden-updates` in us-east-1: a private, versioned S3
bucket behind CloudFront at `https://updates.turtlebox.studio`, its certificate and DNS records, and the role
`golden-updates-publish` that this repository's App and Update rollout workflows assume through GitHub OIDC (main and
version tags only), so no AWS keys live here. It also makes the updater signing key pair once, in Secrets Manager
`golden/updater` (us-east-1). That key is never replaced: installed copies trust only its public key, and a new one
would cut them off from updates. The role ARN is written in `app.yml` and `updates-rollout.yml` (not a secret).

Layout under `https://updates.turtlebox.studio/golden/`:

- `<version>/…` signed update packages (never change once uploaded)
- `stable/latest.json`, `nightly/latest.json` the feed each channel's installed copies read

## Publishing (App workflow) and the app side

- Pushes to main and version releases (not pull requests) read the key and address, build with
  `createUpdaterArtifacts`, and bake `GOLDEN_UPDATE_URL` and `GOLDEN_UPDATER_PUBKEY` into the app.
- Each platform uploads its signed packages to `golden/<version>/` (`manifest.mjs fragment`).
- The **Publish the update feed** job then writes `golden/<channel>/latest.json` (`manifest.mjs feed`): nightlies to
  the nightly feed after every main build, version releases to the stable feed after the release is public. A version
  release run by hand can start with `rollout_percent` below 100.
- The app (`apps/desktop/src-tauri/src/updates.rs`, rules in `crates/fin-app/src/updates.rs`) reads the feed for its
  own channel (a prerelease version means nightly), 60 seconds after opening and every 6 hours unless turned off in
  Settings, About, and when the person presses **Check for updates**. It shows a banner and installs only on a press.
  The package is verified against the built-in public key before anything is replaced.

## Rollout, pause and withdrawing a release

Run **Update rollout (run by hand)**: raise the percent (copies keep a random number locally, so raising it only adds
copies), pause (no more copies are offered it) or resume. A check the person asks for skips the percent but not a pause.
To withdraw a bad release, pause it, then restore the previous `latest.json` version in the bucket.

## Limits

- Copies installed before updates existed (0.1.0 and the `0.1.<run>` nightlies) have no updater: they need one manual
  install of a build that has it.
- Windows installers are unsigned, so Windows may still warn on the first manual install. Updates themselves are
  verified with the updater key, not Windows signing.
