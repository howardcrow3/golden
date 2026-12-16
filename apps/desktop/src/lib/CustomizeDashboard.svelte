<script lang="ts">
  import { columnOf, defaultLayout, moveTo, nudge, setShown, widgetDef, type Column, type DashboardLayout } from "./dashboard";

  /** Choose which widgets the Overview shows, and drag them into order in two columns.
   *  The grip also moves a widget with the arrow keys (left and right change column). */
  let { layout, onchange, onclose }: { layout: DashboardLayout; onchange: (l: DashboardLayout) => void; onclose: () => void } = $props();

  const COLS: { col: Column; name: string }[] = [
    { col: 0, name: "Left column" },
    { col: 1, name: "Right column" },
  ];
  let lists: HTMLElement[] = [];
  let dragging = $state<string | null>(null);
  let drop = $state<{ col: Column; index: number } | null>(null);
  let said = $state("");

  /** Where a pointer at (x, y) would drop: the nearer column, then the gap between rows. */
  function target(x: number, y: number): { col: Column; index: number } {
    let col: Column = 0;
    let best = Infinity;
    lists.forEach((el, c) => {
      const r = el.getBoundingClientRect();
      const d = x < r.left ? r.left - x : x > r.right ? x - r.right : 0;
      if (d < best) { best = d; col = c as Column; }
    });
    const rows = [...lists[col].querySelectorAll<HTMLElement>("[data-key]")].filter((el) => el.dataset.key !== dragging);
    let index = rows.length;
    for (let i = 0; i < rows.length; i++) {
      const r = rows[i].getBoundingClientRect();
      if (y < r.top + r.height / 2) { index = i; break; }
    }
    return { col, index };
  }

  function start(e: PointerEvent, key: string) {
    if (e.button > 0) return;
    dragging = key;
    drop = null;
    (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
    e.preventDefault();
  }
  function over(e: PointerEvent) {
    if (dragging) drop = target(e.clientX, e.clientY);
  }
  function end() {
    if (dragging && drop) {
      const next = moveTo(layout, dragging, drop.col, drop.index);
      if (next !== layout) onchange(next);
    }
    dragging = null;
    drop = null;
  }
  function key(e: KeyboardEvent, k: string) {
    const dir = ({ ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right" } as const)[e.key as "ArrowUp"];
    if (!dir) return;
    e.preventDefault();
    const next = nudge(layout, k, dir);
    if (next === layout) return;
    onchange(next);
    const w = next.widgets.find((x) => x.key === k)!;
    const pos = columnOf(next, w.column, true).findIndex((x) => x.key === k) + 1;
    said = `${widgetDef(k)?.label}: ${COLS[w.column].name.toLowerCase()}, position ${pos}`;
    // Keep focus on the grip after the list re-renders.
    queueMicrotask(() => document.querySelector<HTMLElement>(`[data-grip="${k}"]`)?.focus());
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      onclose();
    }
  }
  /** The dialog is moved to the end of the page so it covers the whole window, chat pane too. */
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }
  /** Focus moves into the dialog when it opens. */
  function grab(node: HTMLElement) {
    node.focus();
  }
  let shownCount = $derived(layout.widgets.filter((w) => !w.hidden).length);
</script>

<svelte:window {onkeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="tb-scrim" use:portal onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="dlg" role="dialog" tabindex="-1" use:grab aria-modal="true" aria-labelledby="cust-title" data-testid="customize-dashboard" onpointermove={over} onpointerup={end} onpointercancel={end}>
    <div class="head">
      <div>
        <h2 id="cust-title">Customize dashboard</h2>
        <p>Pick the widgets to show and drag them into place. {shownCount} shown.</p>
      </div>
      <button type="button" class="tb-xbtn" aria-label="Close" onclick={onclose}>×</button>
    </div>
    <div class="cols" class:dragging={!!dragging}>
      {#each COLS as c (c.col)}
        <div class="col">
          <h3>{c.name}</h3>
          <ul bind:this={lists[c.col]} aria-label={c.name}>
            {#each columnOf(layout, c.col, true) as w, i (w.key)}
              {@const def = widgetDef(w.key)!}
              {#if drop && drop.col === c.col && drop.index === i && dragging}<li class="gap" aria-hidden="true"></li>{/if}
              <li data-key={w.key} class:lifted={dragging === w.key} class:off={w.hidden}>
                <button
                  type="button"
                  class="grip"
                  data-grip={w.key}
                  aria-label={`Move ${def.label}. Use arrow keys.`}
                  onpointerdown={(e) => start(e, w.key)}
                  onkeydown={(e) => key(e, w.key)}
                >⠿</button>
                <div class="txt">
                  <span class="name">{def.label}</span>
                  <span class="blurb">{def.blurb}</span>
                </div>
                <label class="sw">
                  <input type="checkbox" role="switch" checked={!w.hidden} aria-label={`Show ${def.label}`} onchange={(e) => onchange(setShown(layout, w.key, (e.currentTarget as HTMLInputElement).checked))} />
                  <span aria-hidden="true"></span>
                </label>
              </li>
            {/each}
            {#if drop && drop.col === c.col && drop.index >= columnOf(layout, c.col, true).filter((x) => x.key !== dragging).length && dragging}<li class="gap" aria-hidden="true"></li>{/if}
          </ul>
        </div>
      {/each}
    </div>
    <div class="foot">
      <button type="button" class="ghost" onclick={() => onchange(defaultLayout())}>Reset to default</button>
      <button type="button" class="primary" onclick={onclose}>Done</button>
    </div>
    <p class="sr" aria-live="polite">{said}</p>
  </div>
</div>

<style>
  .tb-scrim { z-index: 200; }
  .dlg:focus { outline: none; }
  .dlg { width: min(860px, 100%); max-height: min(640px, 100%); background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-lg); box-shadow: var(--shadow-pop); display: flex; flex-direction: column; overflow: hidden; color: var(--body); font-size: 13px; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; padding: 18px 20px 10px; }
  .head h2 { margin: 0; font-size: 16px; color: var(--ink); text-transform: none; letter-spacing: -0.02em; }
  .head p { margin: 4px 0 0; color: var(--muted); }
  .cols { display: grid; grid-template-columns: 1fr 1fr; gap: 24px; padding: 6px 20px 12px; overflow: auto; flex: 1; }
  .cols.dragging { cursor: grabbing; user-select: none; }
  h3 { margin: 0 0 6px; font-size: 11px; font-weight: 500; letter-spacing: 0.06em; text-transform: uppercase; color: var(--muted); }
  ul { list-style: none; margin: 0; padding: 0; min-height: 48px; display: grid; gap: 2px; }
  li { display: flex; align-items: center; gap: 10px; padding: 8px 8px 8px 4px; border-radius: var(--r-sm); background: var(--surface); transition: background 0.12s ease-out, box-shadow 0.12s ease-out, opacity 0.12s; }
  li:hover { background: var(--hover); }
  li.lifted { box-shadow: var(--shadow-pop); opacity: 0.6; }
  li.gap { height: 3px; padding: 0; margin: 2px 0; background: var(--accent); border-radius: 2px; }
  li.off .name { color: var(--muted); }
  .grip { all: unset; cursor: grab; width: 22px; height: 28px; display: grid; place-items: center; color: var(--control); font-size: 15px; border-radius: var(--r-sm); touch-action: none; }
  .grip:hover { color: var(--ink); background: var(--selected); }
  .grip:focus-visible { outline: 2px solid var(--accent); }
  .txt { flex: 1; min-width: 0; display: grid; }
  .name { color: var(--ink); font-weight: 500; }
  .blurb { color: var(--muted); font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sw { position: relative; width: 34px; height: 20px; flex: none; cursor: pointer; }
  .sw input { position: absolute; inset: 0; opacity: 0; margin: 0; cursor: pointer; }
  .sw span { position: absolute; inset: 0; border-radius: var(--r-pill); background: var(--selected); border: 1px solid var(--line); transition: background 0.15s ease-out; }
  .sw span::after { content: ""; position: absolute; top: 2px; left: 2px; width: 14px; height: 14px; border-radius: 50%; background: var(--surface); box-shadow: 0 1px 2px rgba(0, 0, 0, 0.25); transition: transform 0.15s ease-out; }
  .sw input:checked + span { background: var(--accent); border-color: var(--accent); }
  .sw input:checked + span::after { transform: translateX(14px); }
  .sw input:focus-visible + span { outline: 2px solid var(--accent); outline-offset: 2px; }
  .foot { display: flex; justify-content: space-between; padding: 12px 20px; border-top: 1px solid var(--line); }
  .ghost { background: transparent; }
  .primary { background: var(--accent); border-color: var(--accent); color: var(--on-accent); font-weight: 500; }
  .sr { position: absolute; left: -9999px; }
  @media (max-width: 640px) { .cols { grid-template-columns: 1fr; } }
</style>
