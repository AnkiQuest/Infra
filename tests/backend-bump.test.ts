/* SPDX-License-Identifier: AGPL-3.0-or-later */

import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdtempSync, rmdirSync, unlinkSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {test, type TestContext} from 'node:test';

const curl = `#!/usr/bin/env bash
set -eu
url="\${@: -1}"
case "$url" in
  https://repo1.maven.org/maven2/*) exit 22 ;;
  https://repo.maven.apache.org/maven2/*) ;;
  *) exit 22 ;;
esac
case "$url" in
  */ankiquest-backend-android/maven-metadata.xml)
    printf '<version>%s</version>\\n' 2.0.0 1.0.0 ;;
  */ankiquest-backend-android/1.0.0/*.pom|*/ankiquest-backend-android/2.0.0/*.pom)
    exit 0 ;;
  */ankiquest-backend-core/1.0.0/*.pom|*/ankiquest-backend-core/2.0.0/*.pom)
    exit 0 ;;
  */ankiquest-android-backend-testing/1.0.0/*.pom)
    exit 0 ;;
  *) exit 22 ;;
esac
`;

function backend(t: TestContext) {
  const dir = mkdtempSync(join(tmpdir(), 'backend-bump-'));
  const mock = join(dir, 'curl');
  writeFileSync(mock, curl, {mode: 0o755});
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
    assert.notEqual(result.status, 126, 'the fixture must use its curl stub');
    return result;
  };
}

test('finds and verifies a complete Maven release when the first endpoint fails', t => {
  const run = backend(t);
  assert.equal(run('latest').stdout.trim(), '1.0.0');
  assert.equal(run('wait', '1.0.0').status, 0);
});

test('rejects a Maven release with no testing POM', t => {
  const run = backend(t);
  assert.equal(run('wait', '2.0.0').status, 1);
});
