/** One app-wide "your data changed" signal, so every screen, widget and dialog shows a change the
 *  moment it is saved, wherever it was made.
 *
 *  - Every successful write command bumps the revision of the data domains it touches (the
 *    WRITES table below) and fires the window event `golden:data-changed` with those domains.
 *    The invoke wrapper in api.ts does this for every command, so no screen has to remember.
 *  - Writes the shell makes on its own (household sync with a partner) arrive as the Tauri
 *    event `golden:data-changed` and take the same path.
 *  - A view calls `track(...domains)` at the top of the `$effect` that loads its data: the effect
 *    then runs again whenever one of those domains changes.
 *
 *  An editor must not track the domain it saves itself, or a reload could replace what is being
 *  typed. */
import type { Invoke } from "./clientLog";

export const DOMAINS = [
  "household",
  "plans",
  "accounts",
  "transactions",
  "categories",
  "budgets",
  "goals",
  "documents",
  "tax",
  "settings",
  "license",
] as const;
export type Domain = (typeof DOMAINS)[number];

/** The domains a plan projection reads: people, plans, balances, goals and spending. */
export const PLAN: Domain[] = ["household", "plans", "accounts", "goals", "transactions", "budgets", "tax"];
/** Money in and out: transactions and what they are filed under. */
export const MONEY: Domain[] = ["transactions", "accounts", "categories", "budgets"];

const ALL: Domain[] = [...DOMAINS];
const BOOKS: Domain[] = ["transactions", "accounts", "documents", "categories", "budgets"];

/** What each write command changes. Commands that save nothing anyone shows (logs, opening a
 *  folder, exports) map to no domains. Every command the shell offers must be listed here or in
 *  READS: a test checks that against the shell's command list. */
export const WRITES: Record<string, Domain[]> = {
  // People, income, assumptions saved with the household
  save_household: ["household"],
  apply_paystub: ["household"],
  apply_ssa_statement: ["household"],
  use_books_spending: ["household"],
  use_books_business: ["household"],
  save_estate: ["household"],
  save_survivor: ["household"],
  save_glide_path: ["household"],
  save_tax_law: ["household"],
  save_plan_vs_actual: ["household"],
  save_estate_documents: ["household", "documents"],
  add_options_to_plan: ["household", "accounts"],
  keep_whatif: ["household", "plans"],
  // Plans and scenarios
  save_scenario: ["plans"],
  delete_scenario: ["plans"],
  rename_scenario: ["plans"],
  duplicate_scenario: ["plans"],
  move_scenario: ["plans"],
  make_plan: ["plans", "household"],
  undo_make_plan: ["plans", "household"],
  new_plan: ["plans"],
  set_active_plan: ["plans"],
  use_in_base: ["plans", "household", "goals", "accounts"],
  set_item_plans: ["plans", "household", "goals", "accounts"],
  set_pick: ["plans"],
  keep_assumption: ["plans", "household"],
  keep_all_assumptions: ["plans", "household"],
  import_plan_file: ["plans", "household"],
  decide_ask_batch: ALL,
  // Accounts, balances, holdings, debts
  add_manual_account: ["accounts"],
  add_debt: ["accounts"],
  add_holding: ["accounts"],
  save_holdings: ["accounts"],
  set_opening_balance: ["accounts"],
  set_amounts_reversed: ["accounts", "transactions"],
  set_account_group: ["accounts"],
  set_account_owner: ["accounts", "transactions"],
  set_account_side: ["accounts", "transactions"],
  set_not_pay: ["transactions"],
  set_lines_category: ["transactions", "categories", "budgets"],
  set_account_visibility: ["accounts", "transactions"],
  set_debt_terms: ["accounts"],
  add_mortgage: ["accounts", "household", "tax"],
  set_mortgage: ["accounts", "household", "tax"],
  import_past_balances: ["accounts"],
  remove_past_balance: ["accounts"],
  set_portfolio_year: ["accounts"],
  remove_portfolio_year: ["accounts"],
  save_option_grant: ["accounts"],
  delete_option_grant: ["accounts"],
  bank_finish_link: ["accounts", "transactions", "settings"],
  bank_sync_all: ["accounts", "transactions", "settings"],
  bank_unlink: ["accounts", "transactions", "settings"],
  bank_set_paused: ["settings"],
  bank_relink: ["settings"],
  // Transactions and the books
  import_statement: BOOKS,
  import_file: BOOKS,
  import_file_mapped: BOOKS,
  import_folder: BOOKS,
  undo_statement_import: BOOKS,
  reread_statements: BOOKS,
  add_transaction: ["transactions", "accounts"],
  update_manual_transaction: ["transactions", "accounts"],
  delete_transactions: ["transactions", "accounts"],
  restore_transaction: ["transactions", "accounts"],
  set_category: ["transactions"],
  undo_category: ["transactions"],
  set_note_tags: ["transactions"],
  set_merchant_name: ["transactions"],
  set_hidden: ["transactions"],
  set_splits: ["transactions"],
  set_split_owners: ["transactions"],
  set_txn_owner: ["transactions"],
  set_txn_side: ["transactions"],
  set_txn_private: ["transactions"],
  apply_smart_rule: ["transactions"],
  merge_merchants: ["transactions"],
  dismiss_lookalike: ["transactions"],
  rename_biller: ["transactions", "documents"],
  link_bill: ["transactions", "documents"],
  unlink_bill: ["transactions", "documents"],
  link_receipt: ["transactions", "documents"],
  unlink_receipt: ["transactions", "documents"],
  add_journal_entry: ["transactions", "accounts"],
  remove_journal_entry: ["transactions", "accounts"],
  close_month: ["transactions"],
  reopen_month: ["transactions"],
  set_cancel_mark: ["transactions"],
  set_onboarding_answer: ["settings"],
  finish_onboarding_stage: ["settings"],
  skip_onboarding: ["settings"],
  hide_onboarding: ["settings"],
  back_onboarding_stage: ["settings"],
  save_pay_source: ["settings"],
  remove_pay_source: ["settings"],
  add_paystub: ["settings", "documents"],
  set_onboarding_pay_name: ["settings"],
  // Categories and rules
  add_category: ["categories"],
  rename_category: ["categories", "transactions", "budgets"],
  merge_category: ["categories", "transactions", "budgets"],
  set_category_hidden: ["categories"],
  set_category_group: ["categories", "budgets"],
  set_category_parent: ["categories", "budgets"],
  move_category: ["categories"],
  set_category_need: ["categories"],
  save_smart_rule: ["categories"],
  delete_smart_rule: ["categories"],
  move_smart_rule: ["categories"],
  // Budgets
  set_budget: ["budgets"],
  set_budget_kind: ["budgets"],
  set_budget_months: ["budgets"],
  set_budget_rollover: ["budgets"],
  set_planned_income: ["budgets"],
  apply_budget_fill: ["budgets"],
  set_owner_budget: ["budgets"],
  // Goals
  set_goal: ["goals"],
  remove_goal: ["goals"],
  set_pay_down_settings: ["goals"],
  start_progress: ["goals"],
  stop_progress: ["goals"],
  // Documents, folders and filing
  vault_add: ["documents"],
  vault_delete: ["documents", "transactions"],
  vault_read_again: ["documents"],
  file_document: BOOKS,
  file_scan: BOOKS,
  scan_inbox: BOOKS,
  scan_watched_folders: BOOKS,
  scan_with_scanner: BOOKS,
  fix_filed_document: BOOKS,
  forget_statement_correction: ["documents"],
  clear_filing_log: ["documents"],
  add_watched_folder: ["documents"],
  update_watched_folder: ["documents"],
  remove_watched_folder: ["documents"],
  watch_folder: ["documents"],
  stop_watching: ["documents"],
  watch_receipts: ["documents"],
  stop_watching_receipts: ["documents"],
  set_library_folder: ["documents"],
  choose_watch_folder: ["documents"],
  // Taxes and the business
  add_estimated_payment: ["tax"],
  remove_estimated_payment: ["tax"],
  set_prior_year_tax: ["tax"],
  set_schedule_c_line: ["tax"],
  set_business_enabled: ALL,
  // Settings
  set_ai_settings: ["settings"],
  set_company_logos: ["settings"],
  download_company_logos: ["settings"],
  set_assistant_access: ["settings"],
  set_assistant_suggestions: ["settings"],
  clear_assistant_log: ["settings"],
  decide_suggestion: ALL,
  set_backup_settings: ["settings"],
  choose_backup_folder: ["settings"],
  back_up_now: ["settings"],
  set_update_auto_check: ["settings"],
  set_recap_notice: ["settings"],
  save_dashboard_layout: ["settings"],
  save_view: ["settings"],
  delete_view: ["settings"],
  save_watch_lists: ["settings"],
  set_model: ["settings"],
  remove_model: ["settings"],
  start_model_download: ["settings"],
  cancel_model_download: ["settings"],
  clear_ai_activity: ["settings"],
  clear_ai_usage: ["settings"],
  // Licence and terms
  activate_license: ["license"],
  accept_terms: ["license"],
  // Everything at once
  restore_backup: ALL,
  erase_all_data: ALL,
  household_sync_now: ALL,
  settle_household_conflict: ALL,
  join_household: ALL,
  accept_household_partner: ALL,
  leave_household: ALL,
  remove_household_partner: ALL,
  start_household: ALL,
  choose_household_folder: ["settings"],
  // Saves nothing another view shows
  client_log: [],
  os_notify: [],
  mark_recap_seen: [],
  watch_tip_shown: [],
  send_feedback: [],
  save_report: [],
  save_pdf_report: [],
  export_backup: [],
  export_household_workbook: [],
  export_plan_file: [],
  export_transactions: [],
  export_transactions_xlsx: [],
  vault_export: [],
  vault_open: [],
  check_for_update: [],
  install_update: [],
  open_checkout: [],
  open_backup_folder: [],
  open_filed_document: [],
  open_golden_folder: [],
  open_scanner_app: [],
  new_household_invite: [],
  add_to_claude_desktop: [],
};

/** Commands that only read. Listed so a new command can't be left out of WRITES by accident. */
export const READS = new Set<string>(
  `aca_estimate accounts accounts_review ai_activity ai_cloud_status ai_notice ai_settings ai_usage all_transactions app_info
  ask ask_changes assistants_page assumptions backtest backtest_compare backup_overview balance_sheet bank_connect
  bank_items bootstrap budget_fill budget_grid budget_groups budget_status business_enabled cancel_marks care_cost
  cash_flow categories category_choices category_list category_overview category_parents company_logo_images
  company_logos_on compare_scenarios connections csv_preview daf_bunching dashboard_layout debt_plan
  downloads_folder espp_purchase estate_documents estate_report estimate_tax estimate_value estimated_payments
  explain_result family_timeline feedback_available filing_log forecast found_estimated_payments gains_from_documents
  glide_path goals harvest_plan holdings household household_conflicts household_is_saved plan_needs_setup household_pending
  household_status inbox_folder insights interview_prefill investment_checkup item_plans item_states library_folder
  license_status list_scanners list_scenarios log_folder log_tail match_bills match_receipts merchant_lookalikes
  mine_yours_ours model_progress model_settings model_status month_close_check mortgage_offset needs_wants read_mortgage_statement
  net_worth_history net_worth_series options_summary option_grants owner_choices parse_holdings past_balances pay_down
  pending_suggestions pending_update plan_cards plan_check plan_from_books plan_summary plan_vs_actual
  preview_household preview_smart_rule pricing prior_year_tax progress quarterly_estimate quick_plan read_paystub
  read_ssa_statement recap_notice receipt_folder recently_deleted recurring recurring_lines line_sources refine_plan rent_vs_buy retire_when
  roth_explore rsu_vest run_plan safe_spend saved_views scanner_choice schedule_c schedule_c_lines sepp setup_progress onboarding
  side_suggestions simulated_future simulated_futures smart_rules spending_pace ss_explore statement_corrections
  stress_test student_loan_candidates student_loans_view suggest_allocation suggest_assumptions suggest_categories
  suggested_added survivor_outlook tax_by_rate tax_law tax_plan_search terms_acceptance transaction_history
  transactions undo_history undoable_plan update_settings vault_list viewed_plan watch_lists watch_tip_due
  watched_folder watched_folders weekly_recap whatif withholding_check yearly_returns
  mortgage_details mortgage_summary preview_mortgage mortgage_homes mortgage_tax_year`
    .split(/\s+/)
    .filter(Boolean),
);

/** The domains a command changes; none for a read. A command nobody listed counts as changing
 *  everything, so a forgotten write still refreshes the app. */
export function domainsOf(cmd: string): Domain[] {
  if (cmd in WRITES) return WRITES[cmd];
  if (READS.has(cmd)) return [];
  return ALL;
}

const rev = $state<Record<Domain, number>>(Object.fromEntries(DOMAINS.map((d) => [d, 0])) as Record<Domain, number>);

/** Read inside a `$effect` (before any await) to run that effect again when these domains change.
 *  With no domains it follows every change. Returns the summed revision, handy as a cache key. */
export function track(...domains: Domain[]): number {
  let sum = 0;
  for (const d of domains.length ? domains : DOMAINS) sum += rev[d];
  return sum;
}

/** The revision of one domain right now, without subscribing. */
export function revision(d: Domain): number {
  return rev[d];
}

let pending = new Set<Domain>();
let scheduled = false;

/** Say these domains changed. Changes in the same tick are sent together, once. */
export function changed(domains: readonly string[]): void {
  for (const d of domains) if ((DOMAINS as readonly string[]).includes(d)) pending.add(d as Domain);
  if (!pending.size || scheduled) return;
  scheduled = true;
  queueMicrotask(flush);
}

function flush() {
  scheduled = false;
  const ds = [...pending];
  pending = new Set();
  for (const d of ds) rev[d] += 1;
  if (typeof window !== "undefined") {
    window.dispatchEvent(new CustomEvent("golden:data-changed", { detail: { domains: ds } }));
  }
}

/** Run `fn` when any of `domains` changes (all of them when empty). Returns the unsubscribe. For
 *  code outside an effect; inside one, `track` is simpler. */
export function onDataChange(domains: Domain[], fn: (changed: Domain[]) => void): () => void {
  if (typeof window === "undefined") return () => {};
  const listener = (e: Event) => {
    const got = ((e as CustomEvent).detail?.domains ?? []) as Domain[];
    if (!domains.length || got.some((d) => domains.includes(d))) fn(got);
  };
  window.addEventListener("golden:data-changed", listener);
  return () => window.removeEventListener("golden:data-changed", listener);
}

const wrapped = new WeakMap<Invoke, Invoke>();

/** Wrap an invoke so each successful write announces what it changed. The same invoke always
 *  gets the same wrapper, and wrapping a wrapper changes nothing. */
export function notifying(raw: Invoke): Invoke {
  if (wrapped.has(raw)) return wrapped.get(raw)!;
  if ((raw as { __notifying?: true }).__notifying) return raw;
  const w: Invoke = (cmd, args) => {
    // Same arguments and the very same promise the caller would get, so timing doesn't change.
    const out = args === undefined ? raw(cmd) : raw(cmd, args);
    const ds = domainsOf(cmd);
    if (ds.length) Promise.resolve(out).then(() => changed(ds), () => {});
    return out;
  };
  (w as { __notifying?: true }).__notifying = true;
  wrapped.set(raw, w);
  return w;
}
