/* SPDX-License-Identifier: AGPL-3.0-or-later */

import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {test} from 'node:test';

// The disposable bare-remote tests in source-watch cover the Git decisions.
// Keep both workflow callers on that path when no pull request is open.
for (const [job, open, proposal] of [
  ['sync', '$OPEN', 'source-watch propose "$FORK" "$BRANCH" "$SYNC" .'],
  ['backend-bump', '$open', 'source-watch propose "$repo" "$base" backend-bump app'],
]) {
  test(`${job} preserves existing proposal branches`, () => {
    const file = new URL(`../.github/workflows/${job}.yml`, import.meta.url);
    const workflow = readFileSync(file, 'utf8');
    assert.doesNotMatch(workflow, /git .*push .*?(--delete|--force| -[fd] | :refs\/heads)/);
    const lines = workflow.split('\n').map(line => line.trim());
    const calls = lines.filter(line => /^git (?:-C app )?push /.test(line));
    assert.equal(calls.length, 1, 'only open requests push directly');
    const push = lines.indexOf(calls[0]);
    const guard = lines.lastIndexOf(`if [ -n "${open}" ]; then`, push);
    const fallback = lines.indexOf('else', push);
    assert.ok(guard >= 0 && push === guard + 1);
    assert.ok(fallback > push && lines[fallback + 1] === proposal);
    assert.ok(lines.indexOf('fi', push) > fallback);
  });
}
