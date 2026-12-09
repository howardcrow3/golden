# Using Golden from an AI assistant (MCP)

Golden includes a local **Model Context Protocol** server so that an assistant app on your
computer, such as Claude Desktop, can answer questions from your Golden data. The assistant app
starts Golden as `<Golden> --mcp` and talks to it over stdin/stdout. Golden opens no network port
and sends nothing anywhere itself.

## Turning it on

Access is **off** until you turn it on in **Settings, Assistants**. While it is off, an assistant
can still connect and see the list of tools, but every call answers with how to turn access on.

Turning it on is listed on the **Connections** page and ends **Private mode**: Golden answers only
on this computer, but a cloud assistant sends what it reads to its own AI service.

Every call an assistant makes is written to a short log (the last 50: tool name, time, whether it
worked, never the answer), shown in Settings, Assistants, where you can clear it.

## Tools

All tools only read. Amounts are whole cents. Transfers, refunds and duplicates are already netted
out (Golden's no-double-counting rule), and the server tells the assistant so when it connects.

`accounts`, `balance_sheet`, `cash_flow`, `categories`, `budget_status`, `forecast`, `recurring`,
`debt_plan`, `insights`, `net_worth_history`, `suggest_allocation`, plus planning tools that
answer from the saved household: `retirement_plan`, `safe_spend`, `retire_when` and
`investment_checkup`.

Second set (`crates/fin-app/src/mcp_tools.rs`): `transactions` (search, category, uncategorized,
up to 200 lines), `ask` (plain-English questions answered from the ledger), `what_if` (before and
after for a plan change, never saved), `scenarios`, `compare_scenarios`, `goals`, `tax_estimate`,
`schedule_c`, `quarterly_estimate`, `withholding_check`, `documents` (vault metadata and read
fields, never file contents), `household` and `progress`.

Third set (`mcp_plan.rs`): `roth_conversions`, `social_security_ages`, `history_replay`,
`compare_mixes`, `budgets`, `holdings`, `estimated_payments`, `gain_harvesting`, `closed_months`, `plan_check`,
`month_close_check`, `watch_lists`, `cancel_list`. `cash_flow`, `categories`, `budget_status` and `budgets` take an
optional business/personal `side`.

Prompts (`prompts/list`): `monthly_review`, `retirement_checkup`, `tidy_categories`, `tax_check`.

Every tool carries `readOnlyHint: true` and `openWorldHint: false`. A test fails if a tool is
ever added whose name suggests it imports, edits, deletes, restores or activates anything.

## Suggesting changes (approve in Golden)

A second switch, **Let assistants suggest changes**, adds `propose_category`, `propose_note`,
`propose_goal`, `propose_budget`, `propose_scenario` and `propose_cancel_mark`, plus `suggestions` to see what happened.
A propose tool checks the change and stores it as a proposal (one setting row
`mcp_proposal:<id>` each, so the app and the server never overwrite each other); it changes
nothing. Golden shows a banner, and the change is made only when the person presses Approve in
Settings, Assistants, through the same function and checks as doing it by hand (licence lock,
closed months). An approval that no longer works is marked failed with the reason. At most 25
wait at once. These tools carry `readOnlyHint: false` and `destructiveHint: false`.

## Setting up Claude Desktop

Settings, Assistants shows the exact command for your copy of Golden. The config file is
`~/Library/Application Support/Claude/claude_desktop_config.json` on macOS and
`%APPDATA%\Claude\claude_desktop_config.json` on Windows, except the Store (MSIX) build of
Claude Desktop, which reads its own copy at
`%LOCALAPPDATA%\Packages\Claude_<id>\LocalCache\Roaming\Claude\claude_desktop_config.json`
(Golden looks for a `Claude_` package first):

```json
{ "mcpServers": { "golden": { "command": "/Applications/Golden.app/Contents/MacOS/golden-desktop", "args": ["--mcp"] } } }
```

Restart Claude Desktop after changing it.

If Golden has no data yet (or its database will not open), the server still connects and each
tool explains what to do. CI checks on every macOS and Windows build that the server answers
over a pipe, which is how assistant apps start it.
