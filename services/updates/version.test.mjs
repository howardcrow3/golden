import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { compareVersions, nightlyVersion, releaseVersion, MSI_MAX } from './version.mjs';

test('release tags build their own number', () => {
  assert.equal(releaseVersion('v0.1.0'), '0.1.0');
  assert.equal(releaseVersion('1.12.3'), '1.12.3');
  assert.throws(() => releaseVersion('v0.2.0-5'));
  assert.throws(() => releaseVersion('nightly'));
});

test('a nightly is a prerelease of the next minor version', () => {
  assert.equal(nightlyVersion('v0.1.0', 561), '0.2.0-561');
  assert.equal(nightlyVersion('v1.4.2', '7'), '1.5.0-7');
  assert.equal(nightlyVersion('', 3), '0.1.0-3');
});

test('nightlies sort above the stable they follow and below the next stable', () => {
  const n = nightlyVersion('v0.1.0', 561);
  assert.equal(compareVersions(n, '0.1.0'), 1);
  assert.equal(compareVersions(n, '0.1.9'), 1);
  assert.equal(compareVersions(n, '0.2.0'), -1);
  // Later runs are newer, numerically (not as text: 1000 > 999).
  assert.equal(compareVersions('0.2.0-1000', '0.2.0-999'), 1);
  // The old 0.1.<run> nightlies are below every new one, so they upgrade cleanly.
  assert.equal(compareVersions(n, '0.1.560'), 1);
});

test('run numbers must fit a Windows installer version', () => {
  assert.equal(nightlyVersion('v0.1.0', MSI_MAX), `0.2.0-${MSI_MAX}`);
  assert.throws(() => nightlyVersion('v0.1.0', MSI_MAX + 1), /65535/);
  assert.throws(() => nightlyVersion('v0.1.0', 0));
  assert.throws(() => nightlyVersion('v0.1.0', 'x'));
});

test('compareVersions follows semver for releases', () => {
  assert.equal(compareVersions('1.0.0', '1.0.0'), 0);
  assert.equal(compareVersions('1.0.10', '1.0.9'), 1);
  assert.equal(compareVersions('0.9.0', '1.0.0'), -1);
  assert.equal(compareVersions('1.0.0-alpha', '1.0.0-1'), 1);
});

test('the command line prints the version', () => {
  const script = fileURLToPath(new URL('./version.mjs', import.meta.url));
  assert.equal(execFileSync('node', [script, 'nightly', 'v0.1.0', '42'], { encoding: 'utf8' }), '0.2.0-42\n');
  assert.equal(execFileSync('node', [script, 'release', 'v0.3.1'], { encoding: 'utf8' }), '0.3.1\n');
});
