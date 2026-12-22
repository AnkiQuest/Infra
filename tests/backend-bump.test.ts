/* SPDX-License-Identifier: AGPL-3.0-or-later */

import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, rmdirSync, unlinkSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {test, type TestContext} from 'node:test';

const VERSION = '0.1.77-anki26.11-ankiquest.13';
const FILES = [
  ['ankiquest-android-backend-testing', 'jar'],
  ['ankiquest-backend-android', 'aar'],
  ['ankiquest-backend-core', 'jar'],
] as const;

// gh with canned answers: VERSIONS is what its --jq prints, ASSETS the release's
// files, LOST one that is gone although SHA256SUMS lists it, UNLISTED one that SHA256SUMS
// leaves out, and UNATTESTED an asset whose attestation does not verify.
const ghStub = `#!/usr/bin/env bash
set -eu
case "$1 $2" in
  'api --paginate')
    [ "$VERSIONS" != unavailable ] || exit 1
    printf '%s\\n' $VERSIONS ;;
  'release download')
    [ "$3 $4 $5 $6" = "v${VERSION} --repo AnkiQuest/Anki-Android-Backend --dir" ]
    cd "$7"
    for name in $ASSETS; do printf '%s' "$name" > "$name"; done
    sha256sum * > SHA256SUMS
    [ -z "$UNLISTED" ] || sed -i "/ [ *]$UNLISTED\$/d" SHA256SUMS
    [ -z "$LOST" ] || rm "$LOST" ;;
  'attestation verify')
    [[ "$*" = *' --repo AnkiQuest/Anki-Android-Backend --signer-workflow AnkiQuest/Anki-Android-Backend/.github/workflows/build-release.yml --source-ref refs/heads/master' ]]
    [ "\${3##*/}" != "$UNATTESTED" ] ;;
  *) exit 99 ;;
esac
`;

const TOML = `[versions]
ankiBackend = '0.1.77-anki26.09.4-ankiquest.12' # Also update expectedPolicy
autoService = "1.1.1"
`;
const METADATA = `<verification-metadata>
   <configuration>
      <verify-metadata>true</verify-metadata>
   </configuration>
   <components>
      <component group="org.ankiquest" name="ankiquest-backend-core" version="old">
      </component>
   </components>
</verification-metadata>
`;

const names = FILES.flatMap(([module, extension]) =>
  ['-javadoc.jar', '-sources.jar', `.${extension}`, '.module'].map(suffix => `${module}-${VERSION}${suffix}`),
);
const poms = FILES.map(([module]) => `${module}-${VERSION}.pom`);

function backend(t: TestContext, {versions = '', files = [...names, ...poms], lost = '', unlisted = '', unattested = '', toml = TOML, metadata = METADATA} = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'backend-bump-'));
  t.after(() => rmSync(dir, {recursive: true}));
  mkdirSync(join(dir, 'gradle'));
  writeFileSync(join(dir, 'gh'), ghStub, {mode: 0o755});
  writeFileSync(join(dir, 'gradle/libs.versions.toml'), toml);
  writeFileSync(join(dir, 'gradle/verification-metadata.xml'), metadata);

  const shell = [
    'dir=$1; shift',
    'if command -v cygpath > /dev/null; then dir=$(cygpath -u "$dir"); fi',
    'export PATH="$dir:$PATH"',
    'test "$(command -v gh)" = "$dir/gh" || exit 126',
    'if [ "$1" = bump ]; then set -- "$@" "$dir"; fi',
    'exec bash tools/backend-bump.sh "$@"',
  ].join('\n');
  const run = (...args: string[]) => {
    const result = spawnSync('bash', ['-c', shell, 'backend-bump', dir, ...args], {
      env: {...process.env, VERSIONS: versions, ASSETS: files.join(' '), LOST: lost, UNLISTED: unlisted, UNATTESTED: unattested},
      encoding: 'utf8',
    });
    assert.ifError(result.error);
    assert.notEqual(result.status, null, 'the subprocess must exit normally');
    assert.notEqual(result.status, 126, 'the fixture must use its gh stub');
    return result;
  };
  const read = (name: string) => readFileSync(join(dir, 'gradle', name), 'utf8');
  return {run, read};
}

test('latest picks the highest version, not the first listed', t => {
  const versions = `0.1.77-anki26.11-ankiquest.9 ${VERSION} 0.1.77-anki26.09.4-ankiquest.12`;
  const result = backend(t, {versions}).run('latest');
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stdout.trim(), VERSION);
});

for (const versions of ['', 'unavailable']) {
  test(`latest fails when the listing is ${versions || 'empty'}`, t => {
    const result = backend(t, {versions}).run('latest');
    assert.notEqual(result.status, 0);
    assert.equal(result.stdout.trim(), '');
  });
}

test('bump writes the version and the hash of every file', t => {
  const {run, read} = backend(t);
  const result = run('bump', VERSION);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(read('libs.versions.toml'), TOML.replace('0.1.77-anki26.09.4-ankiquest.12', VERSION));
  const metadata = read('verification-metadata.xml');
  const [before, after] = METADATA.split(/(?<=<components>\n)[^]*(?=   <\/components>)/);
  assert.ok(metadata.startsWith(before) && metadata.endsWith(after));
  assert.doesNotMatch(metadata, /version="old"/);
  assert.deepEqual(
    [...metadata.matchAll(/<artifact name="(.*)">\n +<sha256 value="(.*)"\/>/g)].map(match => match.slice(1)),
    names.map(name => [name, createHash('sha256').update(name).digest('hex')]),
  );
});

for (const [problem, fixture] of [
  ['a module is missing', {files: [...names.slice(4), ...poms]}],
  ['a listed file is missing', {lost: names[0]}],
  ['a file is not attested', {unattested: names[3]}],
  ['the toml has no ankiBackend line', {toml: '[versions]\n'}],
  ['the metadata has no components', {metadata: '<verification-metadata/>\n'}],
] as const) {
  test(`bump changes nothing when ${problem}`, t => {
    const {run, read} = backend(t, fixture as Parameters<typeof backend>[1]);
    assert.notEqual(run('bump', VERSION).status, 0);
    assert.equal(read('libs.versions.toml'), ('toml' in fixture ? fixture.toml : TOML));
    assert.equal(read('verification-metadata.xml'), ('metadata' in fixture ? fixture.metadata : METADATA));
  });
}

for (const name of [...names, ...poms]) {
  for (const [problem, fixture] of [
    ['is not in the release', {files: [...names, ...poms].filter(file => file !== name)}],
    ['is not in SHA256SUMS', {unlisted: name}],
  ] as const) {
    test(`bump changes nothing when ${name} ${problem}`, t => {
      const {run, read} = backend(t, fixture);
      const result = run('bump', VERSION);
      assert.notEqual(result.status, 0);
      assert.match(result.stderr, new RegExp(`has no ${name.replaceAll('.', '\\.')}$`, 'm'));
      assert.equal(read('libs.versions.toml'), TOML);
      assert.equal(read('verification-metadata.xml'), METADATA);
    });
  }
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
  // Simulate an unavailable release listing and record whether it was needed.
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
