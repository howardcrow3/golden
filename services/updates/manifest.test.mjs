import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { feed, fragment, setRollout } from './manifest.mjs';

const base = 'https://updates.turtlebox.studio/golden/';

test('a fragment points at the versioned package and keeps its signature', () => {
  const f = fragment({ version: '0.2.0', base, platform: 'windows-x86_64-nsis', file: 'out/Golden_0.2.0_x64-setup.exe', signature: 'c2ln\n' });
  assert.deepEqual(f, {
    version: '0.2.0',
    platforms: { 'windows-x86_64-nsis': { url: 'https://updates.turtlebox.studio/golden/0.2.0/Golden_0.2.0_x64-setup.exe', signature: 'c2ln' } },
  });
  // Names with spaces or plus signs are escaped in the address.
  const odd = fragment({ version: '0.3.0-7', base, platform: 'darwin-aarch64', file: 'Golden App.app.tar.gz', signature: 's' });
  assert.equal(odd.platforms['darwin-aarch64'].url, 'https://updates.turtlebox.studio/golden/0.3.0-7/Golden%20App.app.tar.gz');
});

test('fragments refuse what the updater could not use', () => {
  assert.throws(() => fragment({ version: '0.2.0', base, platform: 'darwin-arm64', file: 'a', signature: 's' }), /platform/);
  assert.throws(() => fragment({ version: '0.2.0', base, platform: 'darwin-aarch64', file: 'a', signature: '  ' }), /signature/);
  assert.throws(() => fragment({ version: '0.2.0', base: 'http://x', platform: 'darwin-aarch64', file: 'a', signature: 's' }), /https/);
  assert.throws(() => fragment({ version: 'latest', base, platform: 'darwin-aarch64', file: 'a', signature: 's' }));
});

test('the feed joins every platform with notes and a rollout', () => {
  const mac = fragment({ version: '0.2.0', base, platform: 'darwin-aarch64', file: 'Golden.app.tar.gz', signature: 'm' });
  const win = fragment({ version: '0.2.0', base, platform: 'windows-x86_64', file: 'Golden_0.2.0_x64-setup.exe', signature: 'w' });
  const f = feed({ version: '0.2.0', notes: '  New tax tables.\n', fragments: [mac, win], percent: '25', pubDate: '2026-12-06T00:00:00Z' });
  assert.equal(f.version, '0.2.0');
  assert.equal(f.notes, 'New tax tables.');
  assert.equal(f.pub_date, '2026-12-06T00:00:00Z');
  assert.deepEqual(Object.keys(f.platforms).sort(), ['darwin-aarch64', 'windows-x86_64']);
  assert.deepEqual(f.rollout, { percent: 25, paused: false });
  assert.match(feed({ version: '0.2.0', fragments: [mac] }).pub_date, /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/);
});

test('the feed refuses mixed versions, repeats, nothing, and bad percents', () => {
  const a = fragment({ version: '0.2.0', base, platform: 'darwin-aarch64', file: 'a', signature: 's' });
  const b = fragment({ version: '0.2.1', base, platform: 'windows-x86_64', file: 'b', signature: 's' });
  assert.throws(() => feed({ version: '0.2.0', fragments: [a, b] }), /0\.2\.1/);
  assert.throws(() => feed({ version: '0.2.0', fragments: [a, a] }), /twice/);
  assert.throws(() => feed({ version: '0.2.0', fragments: [] }), /no platforms/);
  assert.throws(() => feed({ version: '0.2.0', fragments: [a], percent: 150 }), /0 to 100/);
});

test('the rollout of a live feed can grow, pause and resume', () => {
  const live = { version: '0.2.0', platforms: {}, rollout: { percent: 10, paused: false } };
  assert.deepEqual(setRollout(live, { percent: '50' }).rollout, { percent: 50, paused: false });
  assert.deepEqual(setRollout(live, { paused: 'true' }).rollout, { percent: 10, paused: true });
  assert.deepEqual(setRollout({ ...live, rollout: { percent: 10, paused: true } }, { paused: 'false' }).rollout, { percent: 10, paused: false });
  // A feed without a rollout block was going to everyone.
  assert.deepEqual(setRollout({ version: '0.2.0' }, { paused: true }).rollout, { percent: 100, paused: true });
  assert.equal(live.rollout.percent, 10, 'the input is not changed');
  assert.throws(() => setRollout(live, { percent: '-1' }));
});

test('the command line writes a fragment and a feed', () => {
  const dir = mkdtempSync(join(tmpdir(), 'golden-feed-'));
  const script = fileURLToPath(new URL('./manifest.mjs', import.meta.url));
  writeFileSync(join(dir, 'pkg.sig'), 'sig-text\n');
  const frag = execFileSync('node', [script, 'fragment', '--version', '0.3.0-12', '--base', base, '--platform', 'darwin-aarch64', '--file', 'Golden.app.tar.gz', '--sig', join(dir, 'pkg.sig')], { encoding: 'utf8' });
  writeFileSync(join(dir, 'mac.json'), frag);
  const out = JSON.parse(execFileSync('node', [script, 'feed', '--version', '0.3.0-12', '--notes-text', 'Build 12', join(dir, 'mac.json')], { encoding: 'utf8' }));
  assert.equal(out.platforms['darwin-aarch64'].signature, 'sig-text');
  assert.equal(out.notes, 'Build 12');
  assert.deepEqual(out.rollout, { percent: 100, paused: false });
  writeFileSync(join(dir, 'live.json'), JSON.stringify(out));
  const paused = JSON.parse(execFileSync('node', [script, 'rollout', join(dir, 'live.json'), '--paused', 'true'], { encoding: 'utf8' }));
  assert.equal(paused.rollout.paused, true);
});
