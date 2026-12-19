# turtlebox

Vendored copy of the shared Turtlebox UI framework (https://github.com/howardcrow3/turtlebox-ui; tokens.css and extensions.css from commit 5901e3c (v0.7: status colors, busy states), shell.css from v0.9 (account menu, PR 18), base.css from 59d15ec, tb-charts.js from ff7235c).
Do not edit tokens.css, base.css, shell.css, extensions.css, charts.css or tb-charts.js here. Change them in turtlebox-ui and copy them over.
Golden-only styles live in ../app.css. Golden's extensions are documented in turtlebox-ui/docs/GOLDEN.md.

downloads.css and tb-downloads.js (with tb-downloads.d.ts) come from turtlebox-ui v0.6 (Downloads panel, docs/DOWNLOADS.md).

list.css, tb-list.js (with tb-list.d.ts) and TbList.svelte come from turtlebox-ui v0.10 (List, docs/LIST.md). TbList.svelte imports ./tb-list.js, so keep the three files together. Component tests: src/lib/TbList.test.ts.

cards.css, tb-cards.js (with tb-cards.d.ts) and TbCardList.svelte come from turtlebox-ui v0.11 (Card list, docs/CARDS.md): grouped, softly raised cards for Loans, Accounts, Banks and Goals. TbCardList.svelte imports ./tb-cards.js, so keep the three together. Component tests: src/lib/TbCardList.test.ts.

sheet.css, TbSheet.svelte, tb-autosave.js (with tb-autosave.d.ts) and tb-autosave.svelte.js (with .d.ts) come from turtlebox-ui v0.14 (data entry, docs/DATA-ENTRY.md): the side sheet and the one autosave timing. TbSheet.svelte imports ./TbIcon.svelte and ./tb-autosave.js; tb-autosave.svelte.js imports ./tb-autosave.js. Golden's lib/autosave.svelte.ts re-exports the shared Autosave.
