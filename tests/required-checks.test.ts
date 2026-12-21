// The required reusable Nix checks must keep their child job names even
// when the code-changed action classifies the change as docs-only.
import assert from 'node:assert/strict';
import {test} from 'node:test';
import fs from 'node:fs';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '..');
const workflow = fs.readFileSync(path.join(root, '.github', 'workflows', 'ci.yml'), 'utf8');

function job(name: string): string {
  const block = workflow.match(new RegExp('^  ' + name + ':\\n((?: {4}[^\\n]*\\n|\\n)*)', 'm'));
  assert.ok(block, 'missing job ' + name);
  return block[1];
}

for (const name of ['flake', 'zizmor']) {
  test(name + ' reports its required child check for docs-only changes', () => {
    const caller = job(name);
    assert.match(caller, /^ {4}needs: changes$/m);
    assert.match(caller, /^ {4}uses: \.\/\.github\/workflows\/nix-check\.yml$/m);
    assert.doesNotMatch(caller, /^ {4}if:/m, 'skipping the caller loses its child check name');
    assert.match(caller, /^ {4}with:$/m);
    assert.equal(
      caller.match(/^ {6}skip: (.+)$/m)?.[1],
      "${{ needs.changes.outputs.code != 'true' }}",
      'skip the expensive work inside the reusable job only for docs-only changes',
    );
  });
}
