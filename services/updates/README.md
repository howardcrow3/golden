# Golden releases and in-app updates

Tooling for version numbers, update feeds and their AWS hosting. Tests: `node --test` in this folder (CI runs them).

## Version numbers (`version.mjs`)

- A version release (tag `v0.2.0`, or the App workflow run by hand with `release_version`) builds exactly that number.
- Every other build is a nightly, numbered `<next minor>.0-<workflow run>`, for example `0.2.0-561` after `v0.1.0`.
  Nightlies always sort above the stable release they follow and below the next one, so a stable update feed can
  never offer one. The prerelease part is digits only because Windows installers accept nothing else (max 65535).
- Until v0.1.0 nightlies were `0.1.<run>`. Those sort below every new nightly, so they upgrade cleanly.
