/* SPDX-License-Identifier: AGPL-3.0-or-later */

import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdtempSync, rmdirSync, unlinkSync, writeFileSync} from 'node:fs';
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
};

function curlStub({metadata = {}, poms = {}, fallback = false}: Fixture) {
  const base = fallback
    ? 'https://repo.maven.apache.org/maven2/org/ankiquest'
    : 'https://repo1.maven.org/maven2/org/ankiquest';
  const responses: string[] = [];
  for (const [artifact, versions] of Object.entries(metadata)) {
    const xml = versions.map(version => `<version>${version}</version>`).join('\n');
    responses.push(`  '${base}/${artifact}/maven-metadata.xml') printf '%s\\n' '${xml}' ;;`);
  }
  for (const [version, artifacts] of Object.entries(poms)) {
    for (const artifact of artifacts) {
      responses.push(`  '${base}/${artifact}/${version}/${artifact}-${version}.pom') exit 0 ;;`);
    }
  }
  return `#!/usr/bin/env bash
set -eu
url="\${@: -1}"
case "$url" in
${responses.join('\n')}
  *) exit 22 ;;
esac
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
