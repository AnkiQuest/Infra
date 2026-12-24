// SPDX-License-Identifier: AGPL-3.0-or-later
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const workflow = readFileSync(new URL("../.github/workflows/nightly.yml", import.meta.url), "utf8");
const guard = "github.ref == 'refs/heads/master' && (github.event_name == 'push' || github.event_name == 'workflow_dispatch') && vars.ANKIQUEST_PUBLICATION_ENABLED == 'true'";

test("the release, cache credential, and image pushes share a fail-closed gate", () => {
    assert.ok(workflow.includes(`PUBLISH: ${'${{'} ${guard} }}`));
    assert.ok(workflow.includes(`CACHIX_AUTH_TOKEN: ${'${{'} ${guard} && secrets.CACHIX_AUTH_TOKEN || '' }}`));
    assert.ok(workflow.includes(`  publish:\n    needs: [wsl, docker]\n    if: ${guard}\n`));
    assert.equal((workflow.match(/authToken: \$\{\{ env\.CACHIX_AUTH_TOKEN \}\}/g) ?? []).length, 3);
    assert.equal((workflow.match(/skipPush: \$\{\{ env\.PUBLISH != 'true' \|\| env\.CACHIX_AUTH_TOKEN == '' \}\}/g) ?? []).length, 3);

    const docker = workflow.split("\n  docker:\n")[1]?.split("\n  publish:\n")[0];
    assert.ok(docker);
    assert.match(docker, /if \[ "\$want" = "\$have" \]; then[\s\S]+if \[ "\$PUBLISH" = true \]; then\n +skopeo copy/);
    assert.match(docker, /if \[ "\$PUBLISH" != true \]; then\n +rm -f[^\n]+\n +continue\n +fi\n +skopeo copy/);
    assert.equal((docker.match(/skopeo copy/g) ?? []).length, 3, "all writes have an explicit gate");
});

test("held master and pull requests retain ordinary image and configuration builds", () => {
    assert.match(workflow, /\n  wsl:\n    runs-on: ubuntu-24\.04/);
    assert.match(workflow, /\n  cache:\n    if: github\.ref == 'refs\/heads\/master'/);
    assert.match(workflow, /if \[ "\$PUBLISH" = true \] && \[ -z "\$CACHIX_AUTH_TOKEN" \]; then/);
    assert.match(workflow, /echo "ready=true" >> "\$GITHUB_OUTPUT"/);
    assert.match(workflow, /\n  docker:\n    needs: cache\n    if: \$\{\{ !cancelled\(\) && needs\.cache\.result != 'failure' \}\}/);
    assert.match(workflow, /nix build --out-link "stream-\$shell" "\.#image-\$shell"/);
    assert.match(workflow, /"\.\/stream-\$shell" > \/mnt\/images\/image\.tar\n +if \[ "\$PUBLISH" != true \]; then/);
    assert.match(workflow, /name: Check the size/);
    assert.match(workflow, /name: Windows configuration/);
    assert.match(workflow, /name: Build the dev shells/);
    assert.match(workflow, /if-no-files-found: error/);
});

test("only explicit opt-in permits a master push or manual publication", () => {
    const parsed = workflow.match(/PUBLISH: \$\{\{ github\.ref == '([^']+)' && \(([^\n]+)\) && vars\.ANKIQUEST_PUBLICATION_ENABLED == '([^']+)' \}\}/);
    assert.ok(parsed);
    const [, releaseRef, sourceEvents, optIn] = parsed;
    const eligible = sourceEvents.split(" || ").map(s => {
        const event = s.match(/^github\.event_name == '([^']+)'$/);
        assert.ok(event);
        return event[1];
    });
    assert.deepEqual(eligible, ["push", "workflow_dispatch"]);
    const allowed = (ref: string, event: string, flag: string) =>
        ref.toLowerCase() === releaseRef.toLowerCase() && eligible.includes(event) && flag.toLowerCase() === optIn.toLowerCase();
    for (const event of ["push", "workflow_dispatch", "pull_request", "merge_group", "schedule"]) {
        for (const flag of ["", "false", "invalid", "true "]) {
            assert.equal(allowed("refs/heads/master", event, flag), false);
        }
        for (const ref of ["refs/heads/topic", "refs/pull/42/merge", "refs/tags/v1", "refs/heads/gh-readonly-queue/master/pr-42"]) {
            assert.equal(allowed(ref, event, "true"), false);
        }
    }
    for (const flag of ["true", "TRUE"]) {
        for (const event of ["push", "workflow_dispatch"]) {
            assert.equal(allowed("refs/heads/master", event, flag), true);
        }
        for (const event of ["pull_request", "merge_group", "schedule"]) {
            assert.equal(allowed("refs/heads/master", event, flag), false);
        }
    }
});
