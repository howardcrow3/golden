# Signing and licence setup (one-time, needs a person)

CI builds installers on every merge to `main`, but two things need accounts and secrets that only a person can create. Until they are done, nightly builds are unsigned and licence activation is off.

## 1. Licence keys (about 2 minutes)

```sh
cargo run -p fin-license --features tool --bin golden-license -- keygen
```

- Keep the **secret** key offline (password manager or hardware key). Anyone holding it can mint licences.
- Put the **public** key in `apps/desktop/src-tauri/license_public_key.txt` and commit it. The app then accepts licences signed with the secret key.
- Issue a licence for a customer with `golden-license issue` (see `--help`). Licences are verified offline, so no server is needed.
- Losing the secret key means no new licences can be issued for that public key; shipping a new public key invalidates old licences, so back it up.

## 2. macOS signing and notarization

`.github/workflows/app.yml` already signs and notarizes the macOS build on pushes to `main` when the secrets below exist. With none set, it builds unsigned as before. Pull-request builds are never signed.

Needs an Apple Developer Program membership ($99/year).

1. In Xcode (Settings > Accounts > Manage Certificates) or at developer.apple.com, create a **Developer ID Application** certificate. In Keychain Access, export it with its private key as `cert.p12` and choose a password.
2. Base64-encode it: `base64 -i cert.p12 | pbcopy`.
3. In the repository, open Settings > Secrets and variables > Actions and add:
   - `APPLE_CERTIFICATE`: the base64 text.
   - `APPLE_CERTIFICATE_PASSWORD`: the `.p12` password.
   - `APPLE_SIGNING_IDENTITY` (optional): for example `Developer ID Application: Your Name (TEAMID)`. Tauri finds it from the certificate if omitted.
4. For notarization, add **one** of:
   - Apple ID: `APPLE_ID` (your Apple ID email), `APPLE_PASSWORD` (an app-specific password from appleid.apple.com), `APPLE_TEAM_ID`.
   - App Store Connect API key: `APPLE_API_ISSUER`, `APPLE_API_KEY` (key ID), `APPLE_API_KEY_P8` (the full text of the `.p8` file).
5. Merge anything to `main`. The macOS job's "Configure Apple signing and notarization" step prints which mode it used. Verify the download with `spctl -a -vv Golden.app` and `xcrun stapler validate Golden.dmg`.

Never paste these values into chat or commit them.

## 3. Windows signing

Pick one:

- **Azure Trusted Signing** (cheapest, no hardware token): configure it and set `bundle.windows.signCommand` in `tauri.conf.json`.
- **EV or OV code-signing certificate**: export a `.pfx`, store it and its password as secrets, import it in the workflow, and set `bundle.windows.certificateThumbprint`.

An unsigned installer shows a SmartScreen warning; an EV certificate removes it immediately, others build reputation over time.

## 4. Release channel

Today every merge refreshes the rolling `nightly` release. Before selling, add a tagged `v1.x` release job that only runs on version tags, so customers never receive a nightly.

## 5. Prices and Paddle

- Prices: `crates/fin-license/data/pricing.json` (core one-time, Plaid per month and Plaid per year, in cents). The Licence screen and tests read it, so change it there only. Currently $39.99, and the Plaid add-on at $9.97 a month or $99.97 a year (the yearly plan is its own Paddle price).
- Paddle price IDs are repository secrets `GOLDEN_PRICE_ID` (core) and `GOLDEN_PLAID_PRICE_ID` (Plaid). CI passes them into the app build. They must be **price** IDs (`pri_...`), not product IDs (`pro_...`); the app refuses a product ID and says so on the Licence screen.
- Changing a price in Paddle creates a new price ID: update the secret too, or checkout would charge the old amount.

## 6. Checkout (shared by all Turtlebox apps)

- `site/checkout/` is a static page that opens Paddle's overlay checkout for any price: `https://<site>/checkout/?price=pri_...&app=<app-slug>`. It uses Paddle's public client-side token (in `checkout.js`) and passes the app slug to Paddle as custom data so the licence service knows which app a sale is for. Other Turtlebox apps just link to it with their own price ID and slug.
- `.github/workflows/pages.yml` publishes `site/` to GitHub Pages. One-time: repository Settings > Pages > Source = GitHub Actions.
- In Paddle, add the Pages domain (for example `howardcrow3.github.io`) to approved domains for checkout.
- Set the repository **variable** `GOLDEN_CHECKOUT_URL` to the page address (for example `https://howardcrow3.github.io/golden/checkout/`). Until it is set, the app's Buy buttons stay off.
- `SALES_OPEN` in `site/checkout/checkout.js` is `false`: the page refuses to open checkout, so nobody can pay before keys can be delivered. Flip it to `true` in the same change that deploys the licence service.
- Licence delivery is the highturtle billing Lambda (see section 7).

## 7. Licence delivery (Paddle webhook, signed key, email)

Golden reuses the Turtlebox billing Lambda in `howardcrow3/highturtle` (`billing/`, AWS, behind `https://turtlebox.studio/api/billing/webhook`). When Paddle reports a completed transaction for the Golden core or Plaid price, it signs a licence with the Golden signing key and emails it to the buyer through SES. The app verifies it offline. Retried webhooks never send twice, and a failed email makes Paddle retry. The existing Paddle destination already sends `transaction.completed`. Each licence says whether it unlocks the app: `"core":true` for a purchase of the app (and for an add-on renewal by someone who already bought it), `"core":false` for the bank add-on bought on its own, which turns on bank sync but not the app. Licences issued before this field existed leave it out and keep unlocking the app.

One-time setup:

1. In the **highturtle** repository, add the variables `GOLDEN_PRICE_ID` and `GOLDEN_PLAID_PRICE_ID` (Settings > Secrets and variables > Actions > Variables). They are the same `pri_...` values as in this repository's secrets; price IDs are not sensitive.
2. Run **Billing setup** in highturtle. It creates `GOLDEN_SIGNING_KEY` in AWS Secrets Manager if missing (nobody sees it) and prints the **public key** in the run's annotations.
3. Put that public key in `apps/desktop/src-tauri/license_public_key.txt` here and merge.
4. Test with one real purchase (the billing Lambda only handles live events): a 100% discount code on the Golden price works. The email arrives and the key activates in the app.

The app's Buy button opens the Golden store page, `https://turtlebox.studio/golden/#buy`, which opens Paddle's checkout. `GOLDEN_CHECKOUT_URL` and `site/checkout/` (GitHub Pages) are an older route and are no longer needed.

The signing key can be read back from Secrets Manager by an AWS admin, so it can be backed up. Issuing a licence by hand: `golden-license issue` (section 1).

## Checklist

- [x] Licence keypair generated in AWS (never seen by anyone), public key committed
- [ ] Apple secrets added and notarization verified on a nightly build
- [ ] Windows signing configured and verified
- [ ] Tagged release workflow added
- [ ] Pages enabled, domain approved in Paddle, `GOLDEN_CHECKOUT_URL` set
- [x] highturtle variables GOLDEN_PRICE_ID / GOLDEN_PLAID_PRICE_ID set and Billing setup run
- [x] Public key committed
- [ ] Sandbox purchase tested, then `SALES_OPEN = true`
