// Version numbers for Golden builds.
//
// A version release is the plain number from its tag (v0.1.0 -> 0.1.0). A nightly build is a prerelease of
// the NEXT minor version after the newest stable release, numbered by the workflow run:
//   newest stable v0.1.0, run 561 -> 0.2.0-561
// so every nightly sorts above the stable it was built after and below the next stable release, and the
// update feeds can never offer a nightly to someone on the stable channel. The prerelease part is only digits
// because the Windows MSI installer accepts nothing else (and at most 65535).
//
//   node version.mjs nightly <latest-stable-tag> <run-number>   prints the nightly version
//   node version.mjs release <tag>                             prints the release version
import { fileURLToPath } from 'node:url';

const STABLE = /^v?(\d+)\.(\d+)\.(\d+)$/;
const ANY = /^v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?$/;
export const MSI_MAX = 65535;

/** The version a release tag builds ("v1.2.3" -> "1.2.3"). Prerelease tags are refused. */
export function releaseVersion(tag) {
  const m = STABLE.exec(String(tag).trim());
  if (!m) throw new Error(`not a release tag: ${tag} (expected vX.Y.Z)`);
  return `${Number(m[1])}.${Number(m[2])}.${Number(m[3])}`;
}

/** The nightly version for workflow run `run`, given the newest stable tag (or nothing before the first one). */
export function nightlyVersion(latestStable, run) {
  const n = Number(run);
  if (!Number.isInteger(n) || n < 1) throw new Error(`bad run number: ${run}`);
  if (n > MSI_MAX) throw new Error(`run number ${n} is above ${MSI_MAX}, which Windows installers cannot hold`);
  const base = latestStable ? releaseVersion(latestStable) : '0.0.0';
  const [major, minor] = base.split('.').map(Number);
  return `${major}.${minor + 1}.0-${n}`;
}

/** Semver order (numeric prereleases compared as numbers; a release sorts above its prereleases). */
export function compareVersions(a, b) {
  const pa = parse(a);
  const pb = parse(b);
  for (let i = 0; i < 3; i++) if (pa.core[i] !== pb.core[i]) return pa.core[i] < pb.core[i] ? -1 : 1;
  if (pa.pre === pb.pre) return 0;
  if (pa.pre === null) return 1;
  if (pb.pre === null) return -1;
  const xa = pa.pre.split('.');
  const xb = pb.pre.split('.');
  for (let i = 0; i < Math.max(xa.length, xb.length); i++) {
    if (xa[i] === undefined) return -1;
    if (xb[i] === undefined) return 1;
    const na = /^\d+$/.test(xa[i]);
    const nb = /^\d+$/.test(xb[i]);
    if (na && nb && Number(xa[i]) !== Number(xb[i])) return Number(xa[i]) < Number(xb[i]) ? -1 : 1;
    if (na !== nb) return na ? -1 : 1;
    if (!na && xa[i] !== xb[i]) return xa[i] < xb[i] ? -1 : 1;
  }
  return 0;
}

function parse(v) {
  const m = ANY.exec(String(v).trim());
  if (!m) throw new Error(`not a version: ${v}`);
  return { core: [Number(m[1]), Number(m[2]), Number(m[3])], pre: m[4] ?? null };
}

function main([cmd, ...args]) {
  if (cmd === 'nightly') return nightlyVersion(args[0] || '', args[1]);
  if (cmd === 'release') return releaseVersion(args[0]);
  throw new Error('usage: version.mjs nightly <latest-stable-tag> <run> | release <tag>');
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    process.stdout.write(main(process.argv.slice(2)) + '\n');
  } catch (e) {
    console.error(e.message);
    process.exit(2);
  }
}
