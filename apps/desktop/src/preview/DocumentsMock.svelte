<script lang="ts">
  import Shell from "./Shell.svelte";
  import TbIcon from "../turtlebox/TbIcon.svelte";
  import TbCardList from "../turtlebox/TbCardList.svelte";
  import type { CardGroup, CardItem } from "../turtlebox/tb-cards";

  const folders = [
    { n: "Chase", c: 38, last: "Dec 3", h: 215, icon: "bank" },
    { n: "Vanguard", c: 24, last: "Nov 30", h: 0, icon: "chart-line-up" },
    { n: "Fidelity", c: 12, last: "Nov 30", h: 140, icon: "island" },
    { n: "Rocket Mortgage", c: 12, last: "Dec 1", h: 265, icon: "house" },
    { n: "Taxes", c: 9, last: "Apr 14", h: 35, icon: "scales" },
    { n: "Receipts", c: 146, last: "Today", h: 20, icon: "receipt" },
  ];
  type Row = CardItem & { icon: string; h: number };
  const d = (key: string, title: string, icon: string, h: number, details: string[], amount: string, note: string, chip?: CardItem["chip"]): Row =>
    ({ key, title, icon, h, details, amount, amountNote: note, chip });
  const groups: CardGroup[] = [
    { key: "check", title: "Needs a look", color: "#c58a2b", note: "Golden wasn't sure", noteTone: "warn", items: [
      d("scan1", "Scan from iPhone, Dec 16", "camera", 40, ["Looks like a receipt", "Costco?"], "$214.80", "Match to a transaction", { label: "Check", tone: "warn" }),
      d("pdf1", "statement (3).pdf", "file-pdf", 0, ["2 accounts in one file"], "Nov 2026", "Pick the accounts", { label: "Check", tone: "warn" }) ] },
    { key: "recent", title: "Filed this week", color: "#3f9b6b", note: "All matched, nothing counted twice", noteTone: "ok", items: [
      d("r1", "Chase Sapphire, Dec 2026", "credit-card", 215, ["Statement", "Chase / 2026"], "41 lines", "All matched", { label: "Imported", tone: "ok" }),
      d("r2", "Rocket Mortgage, Dec 2026", "house", 265, ["Statement", "Rocket Mortgage / 2026"], "$412,380", "Balance updated", { label: "Imported", tone: "ok" }),
      d("r3", "Vanguard Brokerage, Nov 2026", "chart-line-up", 0, ["Statement", "Vanguard / 2026"], "14 holdings", "Prices updated", { label: "Imported", tone: "ok" }),
      d("r4", "Trader Joe's, Dec 14", "receipt", 20, ["Receipt", "Receipts / 2026-12"], "$86.42", "Matched to a card charge"),
      d("r5", "PG&E, Dec 2026", "lightning", 45, ["Bill", "PG&E / 2026"], "$142.10", "Due Jan 6") ] },
  ];
  const byKey = new Map(groups.flatMap((g) => g.items).map((i) => [i.key, i as Row]));
</script>

{#snippet lead(item: CardItem)}
  {@const it = byKey.get(item.key)!}
  <span class="m-lead" style={`--h:${it.h};width:100%;height:100%;border-radius:0`}><TbIcon name={it.icon} weight="duotone" /></span>
{/snippet}

<Shell active="Documents">
  <header class="m-top">
    <div><h1>Documents</h1><p>Statements, bills, receipts and scans, named and filed for you.</p></div>
    <div class="m-tools"><button class="m-ghost"><TbIcon name="magnifying-glass" size={14} />Search</button><button class="m-ghost"><TbIcon name="camera" size={14} />Scan</button><button class="m-primary"><TbIcon name="upload-simple" size={14} />Add files</button></div>
  </header>

  <div class="drop m-well">
    <span class="tb-icon-tile big"><TbIcon name="tray" weight="duotone" size={26} /></span>
    <div><b>Drop statements, bills or photos here</b><p>Golden reads the bank and date, names the file, puts it in Documents/Golden, and imports what's inside.</p></div>
    <span class="m-muted inbox"><TbIcon name="folder-open" size={14} />Also watching your Inbox folder</span>
  </div>

  <div class="folders">
    {#each folders as f (f.n)}
      <button class="folder">
        <span class="m-lead" style={`--h:${f.h}`}><TbIcon name={f.icon} weight="duotone" /></span>
        <b>{f.n}</b><small>{f.c} files · last {f.last}</small>
      </button>
    {/each}
  </div>

  <TbCardList {groups} label="Documents" noun={{ one: "file", many: "files" }} {lead} onopen={() => {}} />
</Shell>

<style>
  .drop { display: grid; grid-template-columns: auto 1fr auto; gap: 18px; align-items: center; padding: 22px 24px; border-radius: 18px; margin-bottom: 18px; border: 1.5px dashed color-mix(in srgb, var(--muted) 35%, transparent); }
  .drop b { color: var(--ink); font-size: 14.5px; } .drop p { margin: 4px 0 0; color: var(--muted); font-size: 12.5px; }
  .big { width: 52px; height: 52px; border-radius: 14px; }
  .inbox { display: inline-flex; gap: 6px; align-items: center; }
  .folders { display: grid; grid-template-columns: repeat(6, 1fr); gap: 14px; margin-bottom: 18px; }
  .folder { all: unset; cursor: pointer; display: grid; gap: 2px; padding: 16px; border-radius: 16px; background: linear-gradient(180deg, var(--raised-2), var(--raised)); box-shadow: var(--sheen), var(--elev-1); transition: transform .15s, box-shadow .15s; }
  .folder:hover { transform: translateY(-2px); box-shadow: var(--sheen), var(--elev-2); }
  .folder .m-lead { margin-bottom: 10px; }
  .folder b { color: var(--ink); font-size: 13.5px; } .folder small { color: var(--muted); font-size: 11.5px; }
</style>
