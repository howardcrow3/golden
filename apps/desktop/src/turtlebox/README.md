# turtlebox

Vendored copy of the shared Turtlebox UI framework (https://github.com/howardcrow3/turtlebox-ui; tokens.css and extensions.css from commit 5901e3c (v0.7: status colors, busy states), shell.css from v0.9 (account menu, PR 18), base.css from 59d15ec, tb-charts.js from ff7235c).
Do not edit tokens.css, base.css, shell.css, extensions.css, charts.css or tb-charts.js here. Change them in turtlebox-ui and copy them over.
Golden-only styles live in ../app.css. Golden's extensions are documented in turtlebox-ui/docs/GOLDEN.md.

downloads.css and tb-downloads.js (with tb-downloads.d.ts) come from turtlebox-ui v0.6 (Downloads panel, docs/DOWNLOADS.md).

list.css, tb-list.js (with tb-list.d.ts) and TbList.svelte come from turtlebox-ui v0.10 (List, docs/LIST.md). TbList.svelte imports ./tb-list.js, so keep the three files together. Component tests: src/lib/TbList.test.ts.

cards.css, tb-cards.js (with tb-cards.d.ts) and TbCardList.svelte come from turtlebox-ui v0.11 (Card list, docs/CARDS.md): grouped, softly raised cards for Loans, Accounts, Banks and Goals. TbCardList.svelte imports ./tb-cards.js, so keep the three together. Component tests: src/lib/TbCardList.test.ts.

sheet.css, TbSheet.svelte, tb-autosave.js (with tb-autosave.d.ts) and tb-autosave.svelte.js (with .d.ts) come from turtlebox-ui v0.14 (data entry, docs/DATA-ENTRY.md): the side sheet and the one autosave timing. TbSheet.svelte imports ./TbIcon.svelte and ./tb-autosave.js; tb-autosave.svelte.js imports ./tb-autosave.js. Golden's lib/autosave.svelte.ts re-exports the shared Autosave.

tiles.css, TbStatTiles.svelte and TbPanelHead.svelte come from turtlebox-ui (Design 2.0 stat tile row and panel heading, docs/DESIGN-2.md section 4). Both import ./TbIcon.svelte.

tb-go.js (with tb-go.d.ts) and TbGoLink.svelte come from turtlebox-ui (empty-state links, docs/DESIGN-2.md section 6a). main.ts and test-setup.ts call setGoHandler(goTo) with Golden's lib/goTo.ts. list.css now matches upstream again (the quiet inline editor rule moved there).

setup.css, tb-setup.js (with tb-setup.d.ts), TbSectionList, TbStageBars, TbStepDots, TbLaterCard, TbRevealedSoFar and TbReveal come from turtlebox-ui (staged onboarding, docs/ONBOARDING.md). SetupScreen, setup/RevealedSoFar and Reveal draw with them; Golden keeps its stages, step words and reveal numbers. Change the shared pieces in turtlebox-ui first, then copy them here.

category-picker.css, tb-category-picker.js (with tb-category-picker.d.ts) and TbCategoryPicker.svelte come from turtlebox-ui v0.15 (category picker, docs/CATEGORY-PICKER.md, PR 38). TbCategoryPicker.svelte imports ./TbIcon.svelte and ./tb-category-picker.js. Golden wraps it in lib/CategoryPick.svelte (data from lib/categoryPicker.svelte.ts); use that everywhere a category is chosen.
