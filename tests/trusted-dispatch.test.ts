// The cross-repository writers run only from the reviewed default branch.
// This is a guard against accidentally dispatching the unmodified workflow
// on a feature branch; protecting the credential itself also requires an
// environment restricted to master, managed outside these workflows.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

const workflows = path.resolve(import.meta.dirname, "..", ".github", "workflows");
const guard = "    if: github.ref == 'refs/heads/master'";

const writers = {
  "sync.yml": ["forks", "sync", "watch", "mirror"],
  "agents.yml": ["agents"],
  "art-pins.yml": ["art"],
  "backend-bump.yml": ["backend-bump"],
};

for (const [file, jobs] of Object.entries(writers)) {
  test(`${file} restricts every writer job and its input matrix to master`, () => {
    const lines = readFileSync(path.join(workflows, file), "utf8").split(/\r?\n/);
    const start = lines.indexOf("jobs:");
    assert.notEqual(start, -1, `${file}: missing jobs`);
    const starts = lines
      .map((line, index) => ({ line, index }))
      .filter(({ line, index }) => index > start && /^  [\w-]+:$/.test(line));
    assert.deepEqual(starts.map(({ line }) => line.trim().slice(0, -1)), jobs);
    for (const [index, { line, index: first }] of starts.entries()) {
      // Only a job-level if counts; a step-level if or a comment doesn't
      // restrict the job's token or its other steps.
      const block = lines.slice(first + 1, starts[index + 1]?.index ?? lines.length);
      assert.deepEqual(block.filter((line) => /^    if:/.test(line)), [guard], `${file}: ${line}`);
    }
  });
}
