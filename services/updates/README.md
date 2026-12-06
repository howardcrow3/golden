# Golden releases and in-app updates

Tooling for version numbers, update feeds and their AWS hosting. Tests: `node --test` in this folder (CI runs them).

## Version numbers (`version.mjs`)

- A version release (tag `v0.2.0`, or the App workflow run by hand with `release_version`) builds exactly that number.
- Every other build is a nightly, numbered `<next minor>.0-<workflow run>`, for example `0.2.0-561` after `v0.1.0`.
  Nightlies always sort above the stable release they follow and below the next one, so a stable update feed can
  never offer one. The prerelease part is digits only because Windows installers accept nothing else (max 65535).
- Until v0.1.0 nightlies were `0.1.<run>`. Those sort below every new nightly, so they upgrade cleanly.

## Hosting (`template.yaml`, `.github/workflows/updates-setup.yml`)

Run **Update hosting setup (AWS, run by hand)** from the Actions tab on main. It deploys stack `golden-updates` in
us-east-1: a private, versioned S3 bucket behind CloudFront at `https://updates.turtlebox.studio`, with its certificate
and DNS records. It also makes the updater signing key pair once, in Secrets Manager `golden/updater` (us-east-1).
That key is never replaced: installed copies trust only its public key, and a new one would cut them off from updates.
The App workflow reads the key and the bucket with the repository's AWS keys, so nothing is copied into GitHub settings.

Layout under `https://updates.turtlebox.studio/golden/`:

- `<version>/…` signed update packages (never change once uploaded)
- `stable/latest.json`, `nightly/latest.json` the feed each channel's installed copies read
