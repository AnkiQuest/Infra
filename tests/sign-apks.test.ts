// The sign-apks action (.github/actions/sign-apks): sign.sh against a fake
// apksigner that, like the real one, writes an .idsig file next to the APK
// unless v4 signing is off, and prints the certificates in CERTS.
import assert from 'node:assert/strict';
import {test} from 'node:test';
import {spawnSync} from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const SIGN = path.resolve(import.meta.dirname, '..', '.github', 'actions', 'sign-apks', 'sign.sh');
const OURS = 'Signer #1 certificate DN: CN=AnkiQuest Companions\nSigner #1 certificate SHA-256 digest: aaaa';
const OTHER = 'Signer #2 certificate DN: CN=Other\nSigner #2 certificate SHA-256 digest: bbbb';

const APKSIGNER = `#!/bin/sh
for apk; do :; done
case "$1 $*" in
  sign*--v4-signing-enabled\\ false*) echo signed >> "$apk" ;;
  sign*) echo signed >> "$apk"; echo v4 > "$apk.idsig" ;;
  *--print-certs*) printf '%s\\n' "$CERTS" ;;
esac
`;

// Runs sign.sh on a.apk and b.apk; returns its exit status, output and the
// files it leaves.
function sign(env: Record<string, string> = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'sign-apks-'));
  const tools = path.join(dir, 'sdk', 'build-tools', '36.0.0');
  fs.mkdirSync(tools, {recursive: true});
  fs.writeFileSync(path.join(tools, 'apksigner'), APKSIGNER, {mode: 0o755});
  const temp = path.join(dir, 'temp');
  fs.mkdirSync(temp);
  const dist = path.join(dir, 'dist');
  fs.mkdirSync(dist);
  for (const name of ['a.apk', 'b.apk']) {
    fs.writeFileSync(path.join(dist, name), '');
  }
  const output = path.join(dir, 'output');
  fs.writeFileSync(output, '');
  const run = spawnSync('bash', [SIGN], {
    cwd: dir,
    encoding: 'utf8',
    env: {
      ...process.env,
      ANDROID_HOME: path.join(dir, 'sdk'),
      RUNNER_TEMP: temp,
      GITHUB_OUTPUT: output,
      GITHUB_REF_TYPE: 'branch',
      FILES: 'dist/*.apk\nnone*.apk\n',
      KEYSTORE: Buffer.from('keystore').toString('base64'),
      KEY_PASSWORD: 'password',
      KEY_ALIAS: 'key',
      CERTIFICATE: 'CN=AnkiQuest Companions',
      CERTS: OURS,
      ...env,
    },
  });
  const result = {
    status: run.status,
    stdout: run.stdout,
    signed: fs.readFileSync(output, 'utf8').includes('signed=true'),
    files: fs.readdirSync(dist).sort(),
    apk: fs.readFileSync(path.join(dist, 'a.apk'), 'utf8'),
    temp: fs.readdirSync(temp),
  };
  fs.rmSync(dir, {recursive: true});
  return result;
}

test('signs every APK without .idsig files and removes the keystore', () => {
  const run = sign();
  assert.equal(run.status, 0, run.stdout);
  assert.ok(run.signed);
  assert.deepEqual(run.files, ['a.apk', 'b.apk']);
  assert.equal(run.apk, 'signed\n');
  assert.deepEqual(run.temp, []);
});

test('the certificate can be named by its digest', () => {
  assert.equal(sign({CERTIFICATE: 'aaaa'}).status, 0);
});

test('another certificate, or a second one, fails', () => {
  for (const certs of [OTHER, `${OURS}\n${OTHER}`, '']) {
    const run = sign({CERTS: certs});
    assert.equal(run.status, 1, certs);
    assert.ok(!run.signed);
    assert.deepEqual(run.temp, []);
  }
});

test('without a keystore a tag fails and a branch is left unsigned', () => {
  assert.equal(sign({KEYSTORE: '', GITHUB_REF_TYPE: 'tag'}).status, 1);
  const run = sign({KEYSTORE: ''});
  assert.equal(run.status, 0);
  assert.ok(!run.signed);
  assert.equal(run.apk, '');
});

test('an empty certificate fails before signing', () => {
  const run = sign({CERTIFICATE: ''});
  assert.equal(run.status, 1);
  assert.equal(run.apk, '');
});

test('files that match nothing fail', () => {
  assert.equal(sign({FILES: 'none*.apk'}).status, 1);
});
