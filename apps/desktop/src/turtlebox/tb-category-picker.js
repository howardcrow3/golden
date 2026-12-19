/**
 * Turtlebox category picker (docs/CATEGORY-PICKER.md). Framework-free rules shared by
 * svelte/TbCategoryPicker.svelte and by plain-HTML apps.
 *
 * Categories come in three kinds (income, transfer, expense) and two levels (parent > child).
 * The picker lists them in sections, the kind that fits the amount's sign first, with recent
 * choices on top, filters as you type, and offers to create the category you typed.
 */

/** Section titles for each kind. Apps may override any of them. */
export const KIND_TITLES = { income: 'Income', transfer: 'Transfers', expense: 'Spending' };

/** The kinds in the order to show them: money in puts Income first, money out puts Spending first. */
export function sectionOrder(sign = 0) {
  if (sign > 0) return ['income', 'transfer', 'expense'];
  if (sign < 0) return ['expense', 'transfer', 'income'];
  return ['expense', 'income', 'transfer'];
}

/** The kind a new category gets when the amount's sign is all we know. */
export function kindForSign(sign = 0) {
  return sign > 0 ? 'income' : 'expense';
}

/** Lower case, accents dropped, so "Café" finds "cafe". */
export function fold(s) {
  return String(s ?? '')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .trim();
}

/**
 * How well `name` matches `query`: 0 no match, 1 somewhere inside, 2 at the start of a word,
 * 3 at the start, 4 exactly. Every word of the query must be found ("din out" finds "Dining out").
 */
export function matchScore(name, query) {
  const n = fold(name);
  const q = fold(query);
  if (!q) return 1;
  if (n === q) return 4;
  if (n.startsWith(q)) return 3;
  const words = q.split(/\s+/).filter(Boolean);
  if (!words.every((w) => n.includes(w))) return 0;
  const starts = (w) => n.startsWith(w) || n.includes(' ' + w) || n.includes('-' + w) || n.includes('&' + w);
  return words.every(starts) ? 2 : 1;
}

/**
 * Group items into a two-level tree per kind, keeping the order they came in. An item whose
 * parent isn't in the list (or is hidden) is shown at the top level. Hidden items are left out
 * unless they are `keep` (the current value).
 * Returns { income: Node[], transfer: Node[], expense: Node[] } where Node is
 * { name, kind, parent: string|null, children: Node[] }.
 */
export function buildTree(items, keep = '') {
  const shown = items.filter((i) => i && i.name && (!i.hidden || i.name === keep));
  const byName = new Map(shown.map((i) => [i.name, i]));
  const out = { income: [], transfer: [], expense: [] };
  const nodes = new Map();
  const kindOf = (i) => (i.kind in out ? i.kind : 'expense');
  for (const i of shown) {
    const p = i.parent && i.parent !== i.name ? byName.get(i.parent) : null;
    if (p && !(p.parent && byName.has(p.parent))) continue; // a child; placed below
    const node = { name: i.name, kind: kindOf(i), parent: null, children: [] };
    nodes.set(i.name, node);
    out[node.kind].push(node);
  }
  for (const i of shown) {
    if (nodes.has(i.name)) continue;
    const parent = nodes.get(i.parent);
    const node = { name: i.name, kind: parent ? parent.kind : kindOf(i), parent: parent ? parent.name : null, children: [] };
    if (parent) parent.children.push(node);
    else out[node.kind].push(node);
  }
  return out;
}

/** Add `name` to the front of the recent list, without repeats, keeping at most `max`. */
export function pushRecent(list, name, max = 5) {
  if (!name) return list.slice(0, max);
  return [name, ...list.filter((n) => n !== name)].slice(0, max);
}

/** Read the recent list saved under `key` (empty when storage is missing or broken). */
export function loadRecents(key, storage = globalThis.localStorage) {
  if (!key || !storage) return [];
  try {
    const v = JSON.parse(storage.getItem(key) ?? '[]');
    return Array.isArray(v) ? v.filter((n) => typeof n === 'string') : [];
  } catch {
    return [];
  }
}

/** Save the recent list under `key`. Storage errors are ignored: recents are a nicety. */
export function saveRecents(key, list, storage = globalThis.localStorage) {
  if (!key || !storage) return;
  try {
    storage.setItem(key, JSON.stringify(list));
  } catch {
    /* full or blocked */
  }
}

/**
 * What creating from `query` would make, or null when nothing should be offered (empty query, or
 * a category with that name exists). "Parent > Child" makes a subcategory of an existing
 * top-level category and takes its kind; otherwise the kind follows the sign.
 * Returns { name, kind, parent }.
 */
export function parseCreate(query, items, sign = 0) {
  const raw = String(query ?? '').trim();
  if (!raw) return null;
  const exists = (n) => items.some((i) => fold(i.name) === fold(n));
  const gt = raw.indexOf('>');
  if (gt > 0) {
    const pName = raw.slice(0, gt).trim();
    const name = raw.slice(gt + 1).trim();
    if (!name) return null;
    const parent = items.find((i) => fold(i.name) === fold(pName) && !i.parent);
    if (parent) return exists(name) ? null : { name, kind: parent.kind in KIND_TITLES ? parent.kind : 'expense', parent: parent.name };
  }
  return exists(raw) ? null : { name: raw, kind: kindForSign(sign), parent: null };
}

/**
 * The rows the open picker shows, in order:
 *   { type: 'head', key, title }
 *   { type: 'option', key, name, kind, parent, depth: 0|1, isParent, score }
 *   { type: 'create', key, name, kind, parent, title }
 * and `active`, the index of the option Enter would pick (the best match, else the current value,
 * else the first option; -1 when there is none).
 *
 * With no query: Recent (up to `maxRecent` that still exist), then each kind's tree in
 * sectionOrder(sign). With a query: only matches, a matching parent with all its children and a
 * matching child under its parent, sections and groups ordered by their best match.
 */
export function pickerRows({ items = [], query = '', sign = 0, recents = [], value = '', titles = {}, allowCreate = true, maxRecent = 5 } = {}) {
  const T = { ...KIND_TITLES, ...titles };
  const tree = buildTree(items, value);
  const rows = [];
  const q = fold(query);
  const option = (n, depth, extra = {}) => ({
    type: 'option',
    key: `${extra.recent ? 'r' : 'o'}:${n.name}`,
    name: n.name,
    kind: n.kind,
    parent: n.parent,
    depth,
    isParent: n.children.length > 0,
    score: extra.score ?? 0,
  });
  let order = sectionOrder(sign);
  if (!q) {
    const all = new Map();
    for (const k of order) for (const n of tree[k]) { all.set(n.name, n); for (const c of n.children) all.set(c.name, c); }
    const rec = recents.map((r) => all.get(r)).filter(Boolean).slice(0, maxRecent);
    if (rec.length) {
      rows.push({ type: 'head', key: 'h:recent', title: T.recent ?? 'Recent' });
      for (const n of rec) rows.push(option(n, 0, { recent: true }));
    }
    for (const k of order) {
      if (!tree[k].length) continue;
      rows.push({ type: 'head', key: `h:${k}`, title: T[k] });
      for (const n of tree[k]) {
        rows.push(option(n, 0));
        for (const c of n.children) rows.push(option(c, 1));
      }
    }
  } else {
    const sections = [];
    for (const [i, k] of order.entries()) {
      const groups = [];
      for (const n of tree[k]) {
        const ps = matchScore(n.name, q);
        const kids = n.children.map((c) => ({ c, s: matchScore(c.name, q) }));
        // A matching parent brings all its children; otherwise only the children that match.
        const shownKids = ps ? kids : kids.filter((x) => x.s > 0);
        if (!ps && !shownKids.length) continue;
        const best = Math.max(ps, ...shownKids.map((x) => x.s));
        groups.push({ n, ps, kids: shownKids, best });
      }
      if (!groups.length) continue;
      groups.sort((a, b) => b.best - a.best); // stable: ties keep tree order
      sections.push({ k, groups, best: groups[0].best, i });
    }
    // Sections keep the sign's order unless another holds a clearly better match.
    sections.sort((a, b) => b.best - a.best || a.i - b.i);
    for (const s of sections) {
      rows.push({ type: 'head', key: `h:${s.k}`, title: T[s.k] });
      for (const g of s.groups) {
        rows.push(option(g.n, 0, { score: g.ps }));
        for (const x of g.kids) rows.push(option(x.c, 1, { score: x.s }));
      }
    }
    const make = allowCreate ? parseCreate(query, items, sign) : null;
    if (make) {
      rows.push({
        type: 'create',
        key: 'c:' + make.name,
        ...make,
        title: make.parent ? `Create “${make.name}” under ${make.parent}` : `Create “${make.name}” in ${T[make.kind]}`,
      });
    }
  }
  return { rows, active: initialActive(rows, q, value) };
}

function initialActive(rows, q, value) {
  let best = -1;
  let bestScore = 0;
  rows.forEach((r, i) => {
    if (r.type === 'option' && r.score > bestScore) { best = i; bestScore = r.score; }
  });
  if (q && best >= 0) return best;
  if (!q && value) {
    const i = rows.findIndex((r) => r.type === 'option' && r.name === value && !r.key.startsWith('r:'));
    if (i >= 0) return i;
  }
  return rows.findIndex((r) => r.type !== 'head');
}

/** The next selectable row from `i` going `delta` (+1 down, -1 up), stopping at the ends. */
export function moveActive(rows, i, delta) {
  let j = i;
  for (;;) {
    j += delta;
    if (j < 0 || j >= rows.length) return i;
    if (rows[j].type !== 'head') return j;
  }
}

/** The first or last selectable row (Home and End). */
export function edgeActive(rows, last = false) {
  const idx = rows.map((r, i) => (r.type === 'head' ? -1 : i)).filter((i) => i >= 0);
  return idx.length ? (last ? idx[idx.length - 1] : idx[0]) : -1;
}

/** "Food › Groceries" for a child, the name alone otherwise. */
export function pathText(name, items) {
  const i = items.find((x) => x.name === name);
  return i && i.parent ? `${i.parent} › ${name}` : name;
}
