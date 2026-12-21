/* SPDX-License-Identifier: AGPL-3.0-or-later */

import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {existsSync, mkdirSync, mkdtempSync, readFileSync, rmdirSync, unlinkSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {test, type TestContext} from 'node:test';

const ANDROID = 'ankiquest-backend-android';
const CORE = 'ankiquest-backend-core';
const TESTING = 'ankiquest-android-backend-testing';
const LEGACY_ANDROID = 'anki-backend-android';
const LEGACY_CORE = 'anki-backend-core';
const LEGACY_TESTING = 'anki-android-backend-testing';

type Fixture = {
  metadata?: Record<string, string[]>;
  poms?: Record<string, string[]>;
  fallback?: boolean;
  unverified?: Record<string, number>;
};

function curlStub({metadata = {}, poms = {}, fallback = false, unverified = {}}: Fixture) {
  const primary = 'https://repo1.maven.org/maven2/org/ankiquest';
  const base = fallback ? 'https://repo.maven.apache.org/maven2/org/ankiquest' : primary;
  // curl -f accepts redirects and other 2xx responses. Simulate that
  // behaviour at the first endpoint before matching successful requests.
  const responses: string[] = Object.entries(unverified).map(([path, status]) =>
    `  '${primary}/${path}') status=${status} ;;`,
  );
  for (const [artifact, versions] of Object.entries(metadata)) {
    const xml = versions.map(version => `<version>${version}</version>`).join('\n');
    responses.push(`  '${base}/${artifact}/maven-metadata.xml') printf '%s\\n' '${xml}'; status=200 ;;`);
  }
  for (const [version, artifacts] of Object.entries(poms)) {
    for (const artifact of artifacts) {
      responses.push(`  '${base}/${artifact}/${version}/${artifact}-${version}.pom') status=200 ;;`);
    }
  }
  return `#!/usr/bin/env bash
set -eu
url="\${@: -1}"
write_status=no
for arg in "$@"; do
  case "$arg" in
    --write-out) write_status=yes ;;
  esac
done
case "$url" in
${responses.join('\n')}
  *) exit 22 ;;
esac
if [ "$write_status" = yes ]; then printf '\\n%s' "$status"; fi
`;
}

function backend(t: TestContext, fixture: Fixture) {
  const dir = mkdtempSync(join(tmpdir(), 'backend-bump-'));
  const mock = join(dir, 'curl');
  writeFileSync(mock, curlStub(fixture), {mode: 0o755});
  t.after(() => {
    unlinkSync(mock);
    rmdirSync(dir);
  });

  const shell = [
    'bin=$1; shift',
    'if command -v cygpath > /dev/null; then bin=$(cygpath -u "$bin"); fi',
    'export PATH="$bin:$PATH"',
    'test "$(command -v curl)" = "$bin/curl" || exit 126',
    'exec bash tools/backend-bump.sh "$@"',
  ].join('\n');
  return (...args: string[]) => {
    const result = spawnSync('bash', ['-c', shell, 'backend-bump', dir, ...args], {
      env: {...process.env, WAIT_MINUTES: '0'},
      encoding: 'utf8',
    });
    assert.ifError(result.error);
    assert.notEqual(result.status, null, 'the subprocess must exit normally');
    assert.notEqual(result.status, 126, 'the fixture must use its curl stub');
    return result;
  };
}

const complete = [ANDROID, CORE, TESTING];
const partial = [ANDROID, CORE];
const fallbackFixture: Fixture = {
  metadata: {[ANDROID]: ['2.0.0', '1.0.0']},
  poms: {'1.0.0': complete, '2.0.0': partial},
  fallback: true,
};

test('finds and verifies a complete Maven release when the first endpoint fails', t => {
  const run = backend(t, fallbackFixture);
  const latest = run('latest');
  assert.equal(latest.status, 0);
  assert.equal(latest.stdout.trim(), '1.0.0');
  assert.equal(run('wait', '1.0.0').status, 0);
});

test('rejects a Maven release with no testing POM', t => {
  const run = backend(t, fallbackFixture);
  assert.equal(run('wait', '2.0.0').status, 1);
});

test('accepts a complete current-coordinate release on the first endpoint', t => {
  const run = backend(t, {
    metadata: {[ANDROID]: ['3.0.0']},
    poms: {'3.0.0': complete},
  });
  const latest = run('latest');
  assert.equal(latest.status, 0);
  assert.equal(latest.stdout.trim(), '3.0.0');
  assert.equal(run('wait', '3.0.0').status, 0);
});

function pomPath(artifact: string, version: string) {
  return `${artifact}/${version}/${artifact}-${version}.pom`;
}

for (const [artifact, status] of [[ANDROID, 301], [CORE, 302], [TESTING, 307], [TESTING, 204]] as const) {
  test(`wait rejects an unverified ${artifact} POM (HTTP ${status})`, t => {
    const run = backend(t, {
      poms: {'3.0.0': complete.filter(name => name !== artifact)},
      unverified: {[pomPath(artifact, '3.0.0')]: status},
    });
    assert.equal(run('wait', '3.0.0').status, 1);
  });
}

test('latest skips a newer version with a redirected testing POM', t => {
  const run = backend(t, {
    metadata: {[ANDROID]: ['3.0.0', '2.0.0']},
    poms: {'2.0.0': complete, '3.0.0': partial},
    unverified: {[pomPath(TESTING, '3.0.0')]: 302},
  });
  const result = run('latest');
  assert.equal(result.status, 0);
  assert.equal(result.stdout.trim(), '2.0.0');
});

test('both listing and POM checks fall back after redirects', t => {
  const run = backend(t, {
    metadata: {[ANDROID]: ['3.0.0']},
    poms: {'3.0.0': complete},
    fallback: true,
    unverified: {
      [`${ANDROID}/maven-metadata.xml`]: 302,
      ...Object.fromEntries(complete.map(artifact => [pomPath(artifact, '3.0.0'), 301])),
    },
  });
  const result = run('latest');
  assert.equal(result.status, 0);
  assert.equal(result.stdout.trim(), '3.0.0');
  assert.equal(run('wait', '3.0.0').status, 0);
});

const badCoordinates = [
  {name: 'legacy-only', metadata: LEGACY_ANDROID, poms: [LEGACY_ANDROID, LEGACY_CORE, LEGACY_TESTING]},
  {name: 'legacy Android POM', metadata: ANDROID, poms: [LEGACY_ANDROID, CORE, TESTING]},
  {name: 'legacy core POM', metadata: ANDROID, poms: [ANDROID, LEGACY_CORE, TESTING]},
  {name: 'legacy testing POM', metadata: ANDROID, poms: [ANDROID, CORE, LEGACY_TESTING]},
];

for (const fixture of badCoordinates) {
  test(`latest rejects a newer ${fixture.name} release`, t => {
    const metadata: Record<string, string[]> = {[ANDROID]: ['1.0.0']};
    (metadata[fixture.metadata] ??= []).unshift('2.0.0');
    const run = backend(t, {
      metadata,
      poms: {'1.0.0': complete, '2.0.0': fixture.poms},
    });
    const latest = run('latest');
    assert.equal(latest.status, 0);
    assert.equal(latest.stdout.trim(), '1.0.0');
  });

  test(`wait rejects a ${fixture.name} release`, t => {
    const run = backend(t, {poms: {'2.0.0': fixture.poms}});
    assert.equal(run('wait', '2.0.0').status, 1);
  });
}

const unusableListings: Array<{name: string; fixture: Fixture}> = [
  {name: 'empty current metadata', fixture: {metadata: {[ANDROID]: []}}},
  {name: 'both endpoints fail', fixture: {}},
  {name: 'no complete version', fixture: {metadata: {[ANDROID]: ['2.0.0']}, poms: {'2.0.0': partial}}},
  {name: 'legacy-only metadata and artifacts', fixture: {
    metadata: {[LEGACY_ANDROID]: ['2.0.0']},
    poms: {'2.0.0': [LEGACY_ANDROID, LEGACY_CORE, LEGACY_TESTING]},
  }},
];

for (const {name, fixture} of unusableListings) {
  test(`latest fails explicitly when ${name}`, t => {
    const result = backend(t, fixture)('latest');
    assert.notEqual(result.status, 0);
    assert.equal(result.stdout.trim(), '');
  });
}

const workflow = readFileSync('.github/workflows/backend-bump.yml', 'utf8');
const findVersion = workflow
  .split('      - name: Find the version\n')[1]
  .split('\n      - name: ')[0]
  .split('        run: |\n')[1]
  .replace(/^ {10}/gm, '');

function find(t: TestContext, dispatched = '', requested = '') {
  const dir = mkdtempSync(join(tmpdir(), 'backend-find-'));
  const tools = join(dir, 'tools');
  mkdirSync(tools);
  const mock = join(tools, 'backend-bump.sh');
  const called = join(dir, 'called');
  const output = join(dir, 'output');
  // Simulate an unavailable Maven listing and record whether it was needed.
  writeFileSync(mock, '#!/usr/bin/env bash\ntouch called\nexit 1\n', {mode: 0o755});
  writeFileSync(output, '');
  t.after(() => {
    if (existsSync(called)) {
      unlinkSync(called);
    }
    unlinkSync(output);
    unlinkSync(mock);
    rmdirSync(tools);
    rmdirSync(dir);
  });

  const result = spawnSync('bash', ['-e', '-o', 'pipefail', '-c', findVersion], {
    cwd: dir,
    env: {...process.env, GITHUB_OUTPUT: 'output', DISPATCHED: dispatched, REQUESTED: requested},
    encoding: 'utf8',
  });
  assert.ifError(result.error);
  assert.notEqual(result.status, null);
  return {...result, output: readFileSync(output, 'utf8'), called: existsSync(called)};
}

test('the automatic workflow lookup reports a failed listing', t => {
  const result = find(t);
  assert.notEqual(result.status, 0);
  assert.equal(result.output, '');
  assert.equal(result.called, true);
});

test('the dispatch version takes precedence without an automatic lookup', t => {
  const result = find(t, '3.0.0', '2.0.0');
  assert.equal(result.status, 0);
  assert.equal(result.output.trim(), 'version=3.0.0');
  assert.equal(result.called, false);
});

test('the requested version does not require an automatic lookup', t => {
  const result = find(t, '', '2.0.0');
  assert.equal(result.status, 0);
  assert.equal(result.output.trim(), 'version=2.0.0');
  assert.equal(result.called, false);
});
