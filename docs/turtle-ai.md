# Turtle AI cloud in Golden

Optional cloud AI, beside the built-in llama.cpp model. The service is High Turtle's Turtle AI
(`https://ai.turtlebox.studio`); its contract is `ai/README.md` in the highturtle repo.

## Where AI runs

- First-run setup asks once, after the terms: **On this computer** (preselected), **Turtle AI cloud**,
  or **No AI for now**. Settings, AI keeps the same choice (`ai_mode` setting).
- Cloud is never chosen for the person. The first time it is picked, a consent dialog says what is
  sent and what never is; the date is saved as `ai_cloud_consent`.
- In cloud mode each feature has a Local/Cloud switch (`ai_feature_<name>`):
  `assistant` (Ask, What if), `categorize` (categorize, name a statement), `explain`
  (plan explanations and assumption suggestions). Categorizing starts on this computer.
- Off means no model at all: every feature uses its built-in rules.

## How it works

- `fin_ai::cloud` is the client: install-key signing (the same keychain key as feedback),
  `/v1/session` token cached until 5 minutes before expiry and renewed once on `401`,
  `/v1/task` with the task's JSON Schema, `/v1/usage`, `/v1/health`. Answers go through the same
  check-and-retry harness as the local model (`task::run_with`).
- `fin_app::turtleai::Router` picks the engine per task. Any cloud failure (402, 429, 5xx,
  network, timeout, licence) answers on this computer instead and leaves a notice for the banner.
  `402 CREDITS` keeps AI on this computer until the reset date; there is no top-up.
- Personal details (on by default): each person's full name and first name become "Person A",
  "Person B" (one per exact spelling) and are restored exactly in the reply; email addresses,
  phone numbers and 12+ digit numbers are replaced. Money is left alone.
- Prompts over 60,000 bytes are not sent (the service refuses about 64 KB with 413).
- One task gets 30 seconds in the cloud across sign-in and retries (20 s per request), and the
  commands that can reach a model (Ask, imports, What if, suggestions) run off the main thread.
- Existing installs that already have a model (built-in or a local address) count as
  "On this computer" and skip the first-run step.
- The AI activity list (Privacy) shows where each run happened and the credits it cost.
- Cloud signs in with the saved licence; without one, cloud is skipped with a notice.

## Not done yet

- Streaming chat (`/v1/chat`): Golden has no free-form chat today; Ask and What if use tasks.
- "Ask me before each cloud request" and the cost warning over 10 credits (Golden's tasks are small).
- The add-on card opens the existing monthly Plaid checkout. `data/pricing.json` still says $100 a
  year; change it to 9997 when the new $99.97 Paddle price replaces the old one.
