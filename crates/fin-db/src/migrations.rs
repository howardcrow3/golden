use rusqlite::Connection;

/// Ordered, append-only migrations. `PRAGMA user_version` records how many have run.
const MIGRATIONS: &[&str] = &[
    // 1: accounts and ledger lines. Every line carries its day and a precomputed key per
    // grain so week/month/quarter/year totals are a plain indexed GROUP BY.
    r#"
    CREATE TABLE account (
        id          INTEGER PRIMARY KEY,
        name        TEXT NOT NULL,
        kind        TEXT NOT NULL CHECK (kind IN ('checking','savings','credit','investment','retirement','loan','property','other')),
        institution TEXT,
        last4       TEXT,
        closed      INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE category (
        id     INTEGER PRIMARY KEY,
        name   TEXT NOT NULL UNIQUE,
        parent INTEGER REFERENCES category(id),
        kind   TEXT NOT NULL CHECK (kind IN ('income','expense','transfer'))
    );
    CREATE TABLE txn (
        id          INTEGER PRIMARY KEY,
        account_id  INTEGER NOT NULL REFERENCES account(id) ON DELETE CASCADE,
        day         TEXT NOT NULL,            -- YYYY-MM-DD
        week_key    TEXT NOT NULL,            -- 2026-W07
        month_key   TEXT NOT NULL,            -- 2026-10
        quarter_key TEXT NOT NULL,            -- 2026-Q4
        year_key    TEXT NOT NULL,            -- 2026
        cents       INTEGER NOT NULL,         -- negative = money out
        payee       TEXT NOT NULL DEFAULT '',
        memo        TEXT NOT NULL DEFAULT '',
        category_id INTEGER REFERENCES category(id),
        stream      TEXT,                     -- income stream label, if any
        dedupe_key  TEXT UNIQUE               -- stable hash so re-importing a file adds nothing
    );
    CREATE INDEX txn_day ON txn(day);
    CREATE INDEX txn_week ON txn(week_key);
    CREATE INDEX txn_month ON txn(month_key);
    CREATE INDEX txn_quarter ON txn(quarter_key);
    CREATE INDEX txn_year ON txn(year_key);
    CREATE INDEX txn_account ON txn(account_id, day);
    "#,
    // 2: household members (birthdates drive age rules).
    r#"
    CREATE TABLE person (
        id         INTEGER PRIMARY KEY,
        name       TEXT NOT NULL,
        birth_date TEXT NOT NULL,
        dependent  INTEGER NOT NULL DEFAULT 0
    );
    "#,
    // 3: small key/value settings (trial start, licence token).
    r#"
    CREATE TABLE setting (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    "#,
    // Opening balance: what the account held before the first imported statement.
    "ALTER TABLE account ADD COLUMN opening_cents INTEGER NOT NULL DEFAULT 0;",
    // Document vault: files kept inside the encrypted database, with the text found in them.
    r#"
    CREATE TABLE document (
        id       INTEGER PRIMARY KEY,
        name     TEXT NOT NULL,
        kind     TEXT NOT NULL,
        year     INTEGER,
        added    TEXT NOT NULL,
        size     INTEGER NOT NULL,
        fields   TEXT NOT NULL DEFAULT '[]',
        body     TEXT NOT NULL DEFAULT '',
        content  BLOB NOT NULL
    );
    "#,
    // Bank connections: lines synced from a bank carry the bank's own id and may be pending.
    r#"
    ALTER TABLE txn ADD COLUMN external_id TEXT;
    ALTER TABLE txn ADD COLUMN pending INTEGER NOT NULL DEFAULT 0;
    CREATE UNIQUE INDEX txn_external ON txn(external_id) WHERE external_id IS NOT NULL;
    CREATE TABLE bank_account (
        bank_account_id TEXT PRIMARY KEY,
        item_id         TEXT NOT NULL,
        account_id      INTEGER NOT NULL REFERENCES account(id) ON DELETE CASCADE
    );
    "#,
    // Your own notes and tags on a transaction (tags are comma separated, lower case).
    r#"
    ALTER TABLE txn ADD COLUMN note TEXT NOT NULL DEFAULT '';
    ALTER TABLE txn ADD COLUMN tags TEXT NOT NULL DEFAULT '';
    "#,
    // Split one transaction across several categories. The parts add up to the amount.
    r#"
    CREATE TABLE split (
        id          INTEGER PRIMARY KEY,
        txn_id      INTEGER NOT NULL REFERENCES txn(id) ON DELETE CASCADE,
        category_id INTEGER NOT NULL REFERENCES category(id),
        cents       INTEGER NOT NULL
    );
    CREATE INDEX split_txn ON split(txn_id);
    "#,
    // A receipt in the vault matched to the transaction it paid for.
    r#"
    CREATE TABLE receipt_link (
        document_id INTEGER PRIMARY KEY REFERENCES document(id) ON DELETE CASCADE,
        txn_id      INTEGER NOT NULL REFERENCES txn(id) ON DELETE CASCADE
    );
    CREATE INDEX receipt_link_txn ON receipt_link(txn_id);
    "#,
    // A purchase and the refund that cancels it: both stay in the list, neither counts in the
    // income and spending totals.
    r#"
    ALTER TABLE txn ADD COLUMN netted INTEGER NOT NULL DEFAULT 0;
    "#,
    // Bank lines a statement has replaced, so a later sync of the same line can't add it again.
    r#"
    CREATE TABLE bank_reconciled (
        external_id TEXT PRIMARY KEY,
        account_id  INTEGER NOT NULL REFERENCES account(id) ON DELETE CASCADE
    );
    "#,
    // The dates each imported file covered, per account, so a row a day or two from a stored
    // one only counts as its copy inside a period one import actually covered. Existing data
    // gets one span per account from its first to last imported day (the earlier rule).
    r#"
    CREATE TABLE import_span (
        id         INTEGER PRIMARY KEY,
        account_id INTEGER NOT NULL REFERENCES account(id) ON DELETE CASCADE,
        first_day  TEXT NOT NULL,
        last_day   TEXT NOT NULL
    );
    CREATE INDEX import_span_account ON import_span(account_id);
    INSERT INTO import_span(account_id, first_day, last_day)
        SELECT account_id, min(day), max(day) FROM txn WHERE external_id IS NULL
        GROUP BY account_id;
    "#,
    // Whether an account's CSV files print charges as positive amounts: NULL means detect it
    // from each file, 1 always turn them round, 0 never.
    r#"
    ALTER TABLE account ADD COLUMN amounts_reversed INTEGER;
    "#,
    // Money back that returns part of a purchase: it lowers spending instead of counting as
    // income.
    r#"
    ALTER TABLE txn ADD COLUMN refund INTEGER NOT NULL DEFAULT 0;
    "#,
    // Personal or business. An account has a side; a line or split part with no side of its
    // own follows its account (or its line). Off unless the person turns on "I have a business".
    r#"
    ALTER TABLE account ADD COLUMN side TEXT NOT NULL DEFAULT 'personal' CHECK (side IN ('personal','business'));
    ALTER TABLE txn ADD COLUMN side TEXT CHECK (side IN ('personal','business'));
    ALTER TABLE split ADD COLUMN side TEXT CHECK (side IN ('personal','business'));
    "#,
    // Whose money: mine, yours or ours. An owner is a household person's id, or 'joint'. An
    // account with no owner is joint; a line or split part with none follows its account (or
    // its line). Like sides, owners are only labels and never add or remove money.
    r#"
    ALTER TABLE account ADD COLUMN owner TEXT;
    ALTER TABLE txn ADD COLUMN owner TEXT;
    ALTER TABLE split ADD COLUMN owner TEXT;
    "#,
    // Who put a line on its side: NULL is by hand; 'rule' is a merchant remembered on a side;
    // 'refund' is money back following the purchase it returns. Only sides not set by hand
    // move again when the rule or the purchase changes.
    r#"
    ALTER TABLE txn ADD COLUMN side_by TEXT CHECK (side_by IN ('rule','refund'));
    "#,
    // A statement line that has taken the place of a bank line: it never takes another, so a
    // later bank line for the same amount a day or two away stays (it is another purchase).
    r#"
    ALTER TABLE txn ADD COLUMN absorbed_bank INTEGER NOT NULL DEFAULT 0;
    "#,
    // Smart rules: a merchant name to show instead of the bank's text, and lines left out of
    // spending, income and budgets (they still count in the account balance).
    r#"
    ALTER TABLE txn ADD COLUMN merchant TEXT;
    ALTER TABLE txn ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0;
    "#,
    // Recently deleted: a deleted line is kept here for 30 days so it can be restored. While it
    // is here, importing the same statement or syncing the same bank line again adds nothing.
    r#"
    CREATE TABLE txn_trash (
        id          INTEGER PRIMARY KEY,      -- the line's own id, reused on restore
        deleted_at  TEXT NOT NULL,            -- YYYY-MM-DD
        row_json    TEXT NOT NULL,
        splits_json TEXT NOT NULL DEFAULT '[]',
        links_json  TEXT NOT NULL DEFAULT '[]',
        dedupe_key  TEXT,
        external_id TEXT
    );
    CREATE INDEX txn_trash_dedupe ON txn_trash(dedupe_key);
    CREATE INDEX txn_trash_external ON txn_trash(external_id);
    CREATE TRIGGER txn_trash_keeps_deleted BEFORE INSERT ON txn
    WHEN (NEW.dedupe_key IS NOT NULL AND EXISTS (SELECT 1 FROM txn_trash WHERE dedupe_key = NEW.dedupe_key))
      OR (NEW.external_id IS NOT NULL AND EXISTS (SELECT 1 FROM txn_trash WHERE external_id = NEW.external_id))
    BEGIN
        SELECT RAISE(IGNORE);
    END;
    "#,
    // History on each line: when it was added and every later change to its category, hidden
    // mark, note, tags, merchant name, side or owner, and who made it (you, a rule, Ask, an
    // assistant, a bank sync). Triggers write it, so no code path can change a line unlogged.
    // `history_actor` holds who is acting right now; with no row, a change is yours.
    r#"
    CREATE TABLE history_actor (k INTEGER PRIMARY KEY CHECK (k = 1), who TEXT NOT NULL);
    CREATE TABLE txn_history (
        id      INTEGER PRIMARY KEY,
        txn_id  INTEGER NOT NULL,
        at      TEXT NOT NULL,            -- local time, YYYY-MM-DD HH:MM:SS
        field   TEXT NOT NULL,            -- added, category, hidden, note, tags, merchant, side, owner, split
        before  TEXT,
        after   TEXT,
        who     TEXT NOT NULL
    );
    CREATE INDEX txn_history_txn ON txn_history(txn_id, id);
    CREATE TRIGGER txn_history_added AFTER INSERT ON txn
    BEGIN
        INSERT INTO txn_history(txn_id, at, field, before, after, who)
        VALUES (NEW.id, datetime('now','localtime'), 'added', NULL, NULL,
                coalesce((SELECT who FROM history_actor WHERE k = 1), 'import'));
    END;
    CREATE TRIGGER txn_history_category AFTER UPDATE OF category_id ON txn WHEN OLD.category_id IS NOT NEW.category_id
    BEGIN
        INSERT INTO txn_history(txn_id, at, field, before, after, who)
        VALUES (NEW.id, datetime('now','localtime'), 'category', OLD.category_id, NEW.category_id,
                coalesce((SELECT who FROM history_actor WHERE k = 1), 'you'));
    END;
    CREATE TRIGGER txn_history_hidden AFTER UPDATE OF hidden ON txn WHEN OLD.hidden IS NOT NEW.hidden
    BEGIN
        INSERT INTO txn_history(txn_id, at, field, before, after, who)
        VALUES (NEW.id, datetime('now','localtime'), 'hidden', OLD.hidden, NEW.hidden,
                coalesce((SELECT who FROM history_actor WHERE k = 1), 'you'));
    END;
    CREATE TRIGGER txn_history_note AFTER UPDATE OF note ON txn WHEN OLD.note IS NOT NEW.note
    BEGIN
        INSERT INTO txn_history(txn_id, at, field, before, after, who)
        VALUES (NEW.id, datetime('now','localtime'), 'note', OLD.note, NEW.note,
                coalesce((SELECT who FROM history_actor WHERE k = 1), 'you'));
    END;
    CREATE TRIGGER txn_history_tags AFTER UPDATE OF tags ON txn WHEN OLD.tags IS NOT NEW.tags
    BEGIN
        INSERT INTO txn_history(txn_id, at, field, before, after, who)
        VALUES (NEW.id, datetime('now','localtime'), 'tags', OLD.tags, NEW.tags,
                coalesce((SELECT who FROM history_actor WHERE k = 1), 'you'));
    END;
    CREATE TRIGGER txn_history_merchant AFTER UPDATE OF merchant ON txn WHEN OLD.merchant IS NOT NEW.merchant
    BEGIN
        INSERT INTO txn_history(txn_id, at, field, before, after, who)
        VALUES (NEW.id, datetime('now','localtime'), 'merchant', OLD.merchant, NEW.merchant,
                coalesce((SELECT who FROM history_actor WHERE k = 1), 'you'));
    END;
    CREATE TRIGGER txn_history_side AFTER UPDATE OF side ON txn WHEN OLD.side IS NOT NEW.side
    BEGIN
        INSERT INTO txn_history(txn_id, at, field, before, after, who)
        VALUES (NEW.id, datetime('now','localtime'), 'side', OLD.side, NEW.side,
                coalesce((SELECT who FROM history_actor WHERE k = 1), 'you'));
    END;
    CREATE TRIGGER txn_history_owner AFTER UPDATE OF owner ON txn WHEN OLD.owner IS NOT NEW.owner
    BEGIN
        INSERT INTO txn_history(txn_id, at, field, before, after, who)
        VALUES (NEW.id, datetime('now','localtime'), 'owner', OLD.owner, NEW.owner,
                coalesce((SELECT who FROM history_actor WHERE k = 1), 'you'));
    END;
    "#,
    // Household-wide ids (couples sync): a row's local integer id differs between two computers,
    // so each synced row also carries a gid that is the same everywhere. Accounts, splits and
    // documents get random ids. A transaction's id comes from what identifies the bank line:
    // the bank's own id, else its account's gid plus the import key (day, amount, payee, memo,
    // copy number), so the same statement imported on two computers gives the same ids once the
    // account is shared. A gid is set when the row is made and never changes.
    r#"
    ALTER TABLE account ADD COLUMN gid TEXT;
    ALTER TABLE txn ADD COLUMN gid TEXT;
    ALTER TABLE split ADD COLUMN gid TEXT;
    ALTER TABLE document ADD COLUMN gid TEXT;
    UPDATE account SET gid = 'a:' || lower(hex(randomblob(16)));
    UPDATE txn SET gid = CASE
        WHEN external_id IS NOT NULL THEN 'x:' || external_id
        WHEN dedupe_key IS NOT NULL AND instr(dedupe_key, '|') > 0
            THEN 'd:' || (SELECT gid FROM account WHERE account.id = txn.account_id)
                 || substr(dedupe_key, instr(dedupe_key, '|'))
        ELSE 't:' || lower(hex(randomblob(16))) END;
    UPDATE split SET gid = 's:' || lower(hex(randomblob(16)));
    UPDATE document SET gid = 'f:' || lower(hex(randomblob(16)));
    CREATE UNIQUE INDEX account_gid ON account(gid);
    CREATE UNIQUE INDEX txn_gid ON txn(gid);
    CREATE UNIQUE INDEX split_gid ON split(gid);
    CREATE UNIQUE INDEX document_gid ON document(gid);
    CREATE TRIGGER account_gid_new AFTER INSERT ON account WHEN NEW.gid IS NULL
    BEGIN
        UPDATE account SET gid = 'a:' || lower(hex(randomblob(16))) WHERE id = NEW.id;
    END;
    CREATE TRIGGER txn_gid_new AFTER INSERT ON txn WHEN NEW.gid IS NULL
    BEGIN
        UPDATE txn SET gid = CASE
            WHEN NEW.external_id IS NOT NULL THEN 'x:' || NEW.external_id
            WHEN NEW.dedupe_key IS NOT NULL AND instr(NEW.dedupe_key, '|') > 0
                THEN 'd:' || (SELECT gid FROM account WHERE account.id = NEW.account_id)
                     || substr(NEW.dedupe_key, instr(NEW.dedupe_key, '|'))
            ELSE 't:' || lower(hex(randomblob(16))) END
        WHERE id = NEW.id;
    END;
    CREATE TRIGGER split_gid_new AFTER INSERT ON split WHEN NEW.gid IS NULL
    BEGIN
        UPDATE split SET gid = 's:' || lower(hex(randomblob(16))) WHERE id = NEW.id;
    END;
    CREATE TRIGGER document_gid_new AFTER INSERT ON document WHEN NEW.gid IS NULL
    BEGIN
        UPDATE document SET gid = 'f:' || lower(hex(randomblob(16))) WHERE id = NEW.id;
    END;
    "#,
    // What a partner's copy of Golden ever receives from an account (couples sync):
    // 'shared' (everything), 'balance' (name, kind and balance, no lines) or 'private'
    // (nothing). A private line in a shared account sends its amount but not its details.
    r#"
    ALTER TABLE account ADD COLUMN visibility TEXT NOT NULL DEFAULT 'shared'
        CHECK (visibility IN ('shared','balance','private'));
    ALTER TABLE txn ADD COLUMN private INTEGER NOT NULL DEFAULT 0;
    "#,
    // Couples sync change capture: with sync on, every change to a synced row is noted in
    // sync_outbox in the same transaction as the change, so no code path can skip it. Inserts
    // note '*', updates note each changed field, deletes keep the row's gid. Split and receipt
    // changes are noted on their transaction and document. Nothing is noted while sync is off
    // or while a partner's changes are being applied.
    r#"
    CREATE TABLE sync_state (
        k        INTEGER PRIMARY KEY CHECK (k = 1),
        on_      INTEGER NOT NULL DEFAULT 0,
        applying INTEGER NOT NULL DEFAULT 0
    );
    INSERT INTO sync_state(k) VALUES (1);
    CREATE TABLE sync_outbox (
        seq   INTEGER PRIMARY KEY AUTOINCREMENT,
        tbl   TEXT NOT NULL,
        rid   INTEGER,
        gid   TEXT,
        field TEXT NOT NULL,
        del   INTEGER NOT NULL DEFAULT 0,
        ms    INTEGER NOT NULL
    );
    CREATE TRIGGER sync_account_ins AFTER INSERT ON account WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1)
    BEGIN
        INSERT INTO sync_outbox(tbl, rid, field, ms) VALUES ('account', NEW.id, '*', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER sync_account_upd AFTER UPDATE OF name, kind, institution, last4, closed, opening_cents, amounts_reversed, side, owner, visibility ON account WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1)
    BEGIN
        INSERT INTO sync_outbox(tbl, rid, gid, field, ms)
        SELECT 'account', NEW.id, NEW.gid, f, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) FROM (
            SELECT 'name' AS f WHERE OLD.name IS NOT NEW.name
            UNION ALL SELECT 'kind' WHERE OLD.kind IS NOT NEW.kind
            UNION ALL SELECT 'institution' WHERE OLD.institution IS NOT NEW.institution
            UNION ALL SELECT 'last4' WHERE OLD.last4 IS NOT NEW.last4
            UNION ALL SELECT 'closed' WHERE OLD.closed IS NOT NEW.closed
            UNION ALL SELECT 'opening_cents' WHERE OLD.opening_cents IS NOT NEW.opening_cents
            UNION ALL SELECT 'amounts_reversed' WHERE OLD.amounts_reversed IS NOT NEW.amounts_reversed
            UNION ALL SELECT 'side' WHERE OLD.side IS NOT NEW.side
            UNION ALL SELECT 'owner' WHERE OLD.owner IS NOT NEW.owner
            UNION ALL SELECT 'visibility' WHERE OLD.visibility IS NOT NEW.visibility);
    END;
    CREATE TRIGGER sync_account_del AFTER DELETE ON account WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1)
    BEGIN
        INSERT INTO sync_outbox(tbl, rid, gid, field, del, ms) VALUES ('account', OLD.id, OLD.gid, '', 1, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER sync_txn_ins AFTER INSERT ON txn WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1)
    BEGIN
        INSERT INTO sync_outbox(tbl, rid, field, ms) VALUES ('txn', NEW.id, '*', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER sync_txn_upd AFTER UPDATE OF account_id, day, cents, payee, memo, category_id, stream, pending, note, tags, side, owner, side_by, merchant, hidden, private, external_id ON txn WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1)
    BEGIN
        INSERT INTO sync_outbox(tbl, rid, gid, field, ms)
        SELECT 'txn', NEW.id, NEW.gid, f, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) FROM (
            SELECT 'account' AS f WHERE OLD.account_id IS NOT NEW.account_id
            UNION ALL SELECT 'day' WHERE OLD.day IS NOT NEW.day
            UNION ALL SELECT 'cents' WHERE OLD.cents IS NOT NEW.cents
            UNION ALL SELECT 'payee' WHERE OLD.payee IS NOT NEW.payee
            UNION ALL SELECT 'memo' WHERE OLD.memo IS NOT NEW.memo
            UNION ALL SELECT 'category' WHERE OLD.category_id IS NOT NEW.category_id
            UNION ALL SELECT 'stream' WHERE OLD.stream IS NOT NEW.stream
            UNION ALL SELECT 'pending' WHERE OLD.pending IS NOT NEW.pending
            UNION ALL SELECT 'note' WHERE OLD.note IS NOT NEW.note
            UNION ALL SELECT 'tags' WHERE OLD.tags IS NOT NEW.tags
            UNION ALL SELECT 'side' WHERE OLD.side IS NOT NEW.side
            UNION ALL SELECT 'owner' WHERE OLD.owner IS NOT NEW.owner
            UNION ALL SELECT 'side_by' WHERE OLD.side_by IS NOT NEW.side_by
            UNION ALL SELECT 'merchant' WHERE OLD.merchant IS NOT NEW.merchant
            UNION ALL SELECT 'hidden' WHERE OLD.hidden IS NOT NEW.hidden
            UNION ALL SELECT 'private' WHERE OLD.private IS NOT NEW.private
            UNION ALL SELECT 'external_id' WHERE OLD.external_id IS NOT NEW.external_id);
    END;
    CREATE TRIGGER sync_txn_del AFTER DELETE ON txn WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1)
    BEGIN
        INSERT INTO sync_outbox(tbl, rid, gid, field, del, ms) VALUES ('txn', OLD.id, OLD.gid, '', 1, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER sync_document_ins AFTER INSERT ON document WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1)
    BEGIN
        INSERT INTO sync_outbox(tbl, rid, field, ms) VALUES ('document', NEW.id, '*', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER sync_document_upd AFTER UPDATE OF name, kind, year, added, fields ON document WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1)
    BEGIN
        INSERT INTO sync_outbox(tbl, rid, gid, field, ms)
        SELECT 'document', NEW.id, NEW.gid, f, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) FROM (
            SELECT 'name' AS f WHERE OLD.name IS NOT NEW.name
            UNION ALL SELECT 'kind' WHERE OLD.kind IS NOT NEW.kind
            UNION ALL SELECT 'year' WHERE OLD.year IS NOT NEW.year
            UNION ALL SELECT 'added' WHERE OLD.added IS NOT NEW.added
            UNION ALL SELECT 'fields' WHERE OLD.fields IS NOT NEW.fields);
    END;
    CREATE TRIGGER sync_document_del AFTER DELETE ON document WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1)
    BEGIN
        INSERT INTO sync_outbox(tbl, rid, gid, field, del, ms) VALUES ('document', OLD.id, OLD.gid, '', 1, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER sync_split_insert AFTER INSERT ON split WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1)
    BEGIN
        INSERT INTO sync_outbox(tbl, rid, field, ms) VALUES ('txn', NEW.txn_id, 'splits', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER sync_split_delete AFTER DELETE ON split WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1)
    BEGIN
        INSERT INTO sync_outbox(tbl, rid, field, ms) VALUES ('txn', OLD.txn_id, 'splits', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER sync_split_update AFTER UPDATE ON split WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1)
    BEGIN
        INSERT INTO sync_outbox(tbl, rid, field, ms) VALUES ('txn', NEW.txn_id, 'splits', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER sync_receipt_insert AFTER INSERT ON receipt_link WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1)
    BEGIN
        INSERT INTO sync_outbox(tbl, rid, field, ms) VALUES ('document', NEW.document_id, 'txn', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER sync_receipt_delete AFTER DELETE ON receipt_link WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1)
    BEGIN
        INSERT INTO sync_outbox(tbl, rid, field, ms) VALUES ('document', OLD.document_id, 'txn', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER sync_receipt_update AFTER UPDATE ON receipt_link WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1)
    BEGIN
        INSERT INTO sync_outbox(tbl, rid, field, ms) VALUES ('document', NEW.document_id, 'txn', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;

    "#,
    // Couples sync bookkeeping: the clock and value of the newest change to each synced field
    // (local or a partner's), deletes kept as tombstones so a late copy can't bring a row back, values
    // that lost to a newer edit (so either partner can switch back), and how far each
    // partner device's files have been read.
    r#"
    CREATE TABLE sync_field (
        tbl   TEXT NOT NULL,
        gid   TEXT NOT NULL,
        field TEXT NOT NULL,
        at    TEXT NOT NULL,
        value TEXT NOT NULL DEFAULT 'null',
        PRIMARY KEY (tbl, gid, field)
    );
    CREATE TABLE sync_tomb (
        tbl TEXT NOT NULL,
        gid TEXT NOT NULL,
        at  TEXT NOT NULL,
        PRIMARY KEY (tbl, gid)
    );
    CREATE TABLE sync_conflict (
        id      INTEGER PRIMARY KEY,
        tbl     TEXT NOT NULL,
        gid     TEXT NOT NULL,
        field   TEXT NOT NULL,
        kept    TEXT NOT NULL,
        lost    TEXT NOT NULL,
        lost_at TEXT NOT NULL,
        at      TEXT NOT NULL,
        settled INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE sync_cursor (
        device TEXT PRIMARY KEY,
        seq    INTEGER NOT NULL
    );
    "#,
    // Couples sync of settings: the keys shared with a partner (set by the app), and notes of
    // their changes.
    r#"
    CREATE TABLE sync_setting_key (key TEXT PRIMARY KEY);
    CREATE TRIGGER sync_setting_ins AFTER INSERT ON setting
    WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1) AND NEW.key IN (SELECT key FROM sync_setting_key)
    BEGIN
        INSERT INTO sync_outbox(tbl, gid, field, ms) VALUES ('setting', NEW.key, '*', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER sync_setting_upd AFTER UPDATE OF value ON setting
    WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1) AND NEW.key IN (SELECT key FROM sync_setting_key)
         AND NEW.value IS NOT OLD.value
    BEGIN
        INSERT INTO sync_outbox(tbl, gid, field, ms) VALUES ('setting', NEW.key, '*', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER sync_setting_del AFTER DELETE ON setting
    WHEN (SELECT on_ = 1 AND applying = 0 FROM sync_state WHERE k = 1) AND OLD.key IN (SELECT key FROM sync_setting_key)
    BEGIN
        INSERT INTO sync_outbox(tbl, gid, field, ms) VALUES ('setting', OLD.key, '*', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    "#,
    // Rows made from a partner's changes: their owner decides what they share.
    r#"
    CREATE TABLE sync_origin (
        tbl TEXT NOT NULL,
        gid TEXT NOT NULL,
        PRIMARY KEY (tbl, gid)
    );
    "#,
    // A log of every AI model call, local and cloud: only metadata (when, which feature and task,
    // which model, token counts, time taken, worked or not, estimated cost). Never the prompt or
    // the answer. Not synced to a partner's copy.
    r#"
    CREATE TABLE ai_call (
        id               INTEGER PRIMARY KEY,
        at               TEXT NOT NULL,            -- local time, YYYY-MM-DD HH:MM:SS
        day              TEXT NOT NULL,            -- local day, YYYY-MM-DD
        feature          TEXT NOT NULL,            -- assistant, categorize, explain, ...
        task             TEXT NOT NULL,            -- the model task, such as whatif
        engine           TEXT NOT NULL CHECK (engine IN ('local','cloud')),
        provider         TEXT NOT NULL,            -- built-in, local server, Turtle AI
        model            TEXT NOT NULL DEFAULT '',
        input_tokens     INTEGER NOT NULL DEFAULT 0,
        output_tokens    INTEGER NOT NULL DEFAULT 0,
        tokens_estimated INTEGER NOT NULL DEFAULT 0, -- 1 when counted from characters
        millis           INTEGER NOT NULL DEFAULT 0,
        ok               INTEGER NOT NULL,
        error_code       TEXT,                     -- a short code, never the message text
        cost_micros      INTEGER,                  -- estimated US dollars x 1,000,000 (cloud only)
        credits          INTEGER                   -- Turtle AI credits charged (cloud only)
    );
    CREATE INDEX ai_call_day ON ai_call(day);
    "#,
];

pub fn run(conn: &mut Connection) -> crate::Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    // A newer build changed the schema in ways this one doesn't know; writing to it could
    // damage the data, so stop before touching anything.
    if version > latest_version() {
        return Err(crate::DbError::Invalid(format!(
            "This data was saved by a newer version of Golden (database version {version}; this copy reads up to {}). Update Golden to open it.",
            latest_version()
        )));
    }
    let current = version.max(0) as usize;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

pub fn latest_version() -> i64 {
    MIGRATIONS.len() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_fresh_db_to_latest() {
        let mut c = Connection::open_in_memory().unwrap();
        run(&mut c).unwrap();
        let v: i64 = c
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, latest_version());
    }

    #[test]
    fn a_database_from_a_newer_golden_is_refused() {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "user_version", latest_version() + 1)
            .unwrap();
        let err = run(&mut c).unwrap_err().to_string();
        assert!(err.contains("newer version of Golden"), "{err}");
        // Nothing was changed.
        let v: i64 = c
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, latest_version() + 1);
    }

    #[test]
    fn rerunning_is_a_no_op() {
        let mut c = Connection::open_in_memory().unwrap();
        run(&mut c).unwrap();
        run(&mut c).unwrap();
        let n: i64 = c
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name='txn'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn import_spans_are_backfilled_from_existing_rows() {
        let mut c = Connection::open_in_memory().unwrap();
        let before = MIGRATIONS
            .iter()
            .position(|m| m.contains("CREATE TABLE import_span"))
            .unwrap();
        for (i, sql) in MIGRATIONS[..before].iter().enumerate() {
            c.execute_batch(sql).unwrap();
            c.pragma_update(None, "user_version", (i + 1) as i64)
                .unwrap();
        }
        c.execute_batch(
            "INSERT INTO account(id, name, kind) VALUES (1, 'Checking', 'checking');
             INSERT INTO txn(account_id, day, week_key, month_key, quarter_key, year_key, cents)
             VALUES (1, '2026-01-03', '', '', '', '', -1), (1, '2026-03-30', '', '', '', '', -2);
             INSERT INTO txn(account_id, day, week_key, month_key, quarter_key, year_key, cents,
                 external_id)
             VALUES (1, '2026-06-01', '', '', '', '', -3, 'bank-1');",
        )
        .unwrap();
        run(&mut c).unwrap();
        let span: (i64, String, String) = c
            .query_row(
                "SELECT account_id, first_day, last_day FROM import_span",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(span, (1, "2026-01-03".into(), "2026-03-30".into()));
    }
}
