// Update feeds (the latest.json each channel's installed copies read).
//
// Each platform build writes a fragment naming its signed update package(s):
//   node manifest.mjs fragment --version 0.2.0 --base https://updates.turtlebox.studio/golden \
//        --platform darwin-aarch64 --file Golden.app.tar.gz --sig Golden.app.tar.gz.sig > darwin.json
// and the feed job joins them:
//   node manifest.mjs feed --version 0.2.0 --notes notes.md --percent 25 darwin.json windows.json > latest.json
// Platform keys follow the Tauri updater: "<os>-<arch>" and optionally "<os>-<arch>-<installer>" (nsis, msi).
// The "rollout" block is read by Golden itself (fin_app::updates): percent of copies offered it, or paused.
import { readFileSync } from 'node:fs';
import { basename } from 'node:path';
import { fileURLToPath } from 'node:url';
import { compareVersions } from './version.mjs';

const PLATFORM = /^(darwin|windows|linux)-(aarch64|x86_64|i686|armv7)(-(nsis|msi|app|appimage|deb|rpm))?$/;

/** One platform entry: where the package is and its signature (the .sig file's text). */
export function fragment({ version, base, platform, file, signature }) {
  if (!PLATFORM.test(platform)) throw new Error(`unknown platform key: ${platform}`);
  compareVersions(version, version); // throws on a malformed version
  const sig = String(signature ?? '').trim();
  if (!sig) throw new Error(`no signature for ${file}`);
  const root = String(base).replace(/\/+$/, '');
  if (!root.startsWith('https://')) throw new Error(`update address must be https: ${base}`);
  const name = encodeURIComponent(basename(file));
  return { version, platforms: { [platform]: { url: `${root}/${version}/${name}`, signature: sig } } };
}

/** The feed: every fragment must be for the same version; later fragments may not repeat a platform. */
export function feed({ version, notes = '', fragments, percent = 100, paused = false, pubDate }) {
  const platforms = {};
  for (const f of fragments) {
    if (f.version !== version) throw new Error(`fragment for ${f.version} in the ${version} feed`);
    for (const [k, v] of Object.entries(f.platforms)) {
      if (platforms[k]) throw new Error(`platform ${k} appears twice`);
      platforms[k] = v;
    }
  }
  if (!Object.keys(platforms).length) throw new Error('no platforms in the feed');
  const p = Number(percent);
  if (!Number.isFinite(p) || p < 0 || p > 100) throw new Error(`rollout percent must be 0 to 100: ${percent}`);
  return {
    version,
    notes: String(notes).trim(),
    pub_date: pubDate ?? new Date().toISOString().replace(/\.\d{3}Z$/, 'Z'),
    platforms,
    rollout: { percent: p, paused: Boolean(paused) },
  };
}

/** Change the rollout of a published feed (raise the percent, pause or resume). */
export function setRollout(current, { percent, paused }) {
  const out = structuredClone(current);
  out.rollout = { percent: 100, paused: false, ...(current.rollout ?? {}) };
  if (percent !== undefined && percent !== '') {
    const p = Number(percent);
    if (!Number.isFinite(p) || p < 0 || p > 100) throw new Error(`rollout percent must be 0 to 100: ${percent}`);
    out.rollout.percent = p;
  }
  if (paused !== undefined && paused !== '') out.rollout.paused = paused === true || paused === 'true';
  return out;
}

function opts(argv) {
  const o = { _: [] };
  for (let i = 0; i < argv.length; i++) {
    if (argv[i].startsWith('--')) o[argv[i].slice(2)] = argv[++i];
    else o._.push(argv[i]);
  }
  return o;
}

function main([cmd, ...rest]) {
  const o = opts(rest);
  if (cmd === 'fragment') {
    return fragment({ version: o.version, base: o.base, platform: o.platform, file: o.file, signature: readFileSync(o.sig, 'utf8') });
  }
  if (cmd === 'feed') {
    return feed({
      version: o.version,
      notes: o.notes ? readFileSync(o.notes, 'utf8') : (o['notes-text'] ?? ''),
      fragments: o._.map((f) => JSON.parse(readFileSync(f, 'utf8'))),
      percent: o.percent ?? 100,
      paused: o.paused === 'true',
    });
  }
  if (cmd === 'rollout') {
    return setRollout(JSON.parse(readFileSync(o._[0], 'utf8')), { percent: o.percent, paused: o.paused });
  }
  throw new Error('usage: manifest.mjs fragment|feed|rollout …');
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    process.stdout.write(JSON.stringify(main(process.argv.slice(2)), null, 2) + '\n');
  } catch (e) {
    console.error(e.message);
    process.exit(2);
  }
}
