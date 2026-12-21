<<<<<<< HEAD
// The shared label set in labels.json is valid and holds every label the
// reusable workflows and Dependabot apply. needs-review.ts keeps "Needs
// Review" on pull requests that wait on a reviewer, from the status and sweep
// jobs; labels.ts makes the label calls every label job shares. The caller,
// ankiquest-labels.yml, is the one every repository copies.
import assert from 'node:assert/strict';
import {test} from 'node:test';
import {createRequire} from 'node:module';
import fs from 'node:fs';
import path from 'node:path';

interface Label {name: string; color: string; description: string; aliases: string[]}

const root = path.resolve(import.meta.dirname, '..');
const workflows = path.join(root, '.github', 'workflows');
const read = (file: string) => fs.readFileSync(path.join(workflows, file), 'utf8');
const labels = JSON.parse(fs.readFileSync(path.join(root, 'labels.json'), 'utf8')) as Label[];

// The rule, and where the jobs check it out: AnkiQuest/Infra's master in
// ./ankiquest-dev of the calling repository.
const RULE = path.join(root, '.github', 'scripts', 'needs-review.ts');
const CHECKOUT = './ankiquest-dev/';
const nodeRequire = createRequire(import.meta.url);
const {MAX_PASSES, State, reviewState, syncLabels} = nodeRequire(RULE);
const CALLS = path.join(root, '.github', 'scripts', 'labels.ts');
const {Outcome, addLabel, removeLabel} = nodeRequire(CALLS);

// GitHub's limits for a label, and the labels Dependabot adds by default for
// the ecosystems in .github/dependabot.yml.
const COLOR = /^[0-9a-f]{6}$/;
const MAX_DESCRIPTION = 100;
const DEPENDABOT = ['dependencies', 'rust', 'github_actions'];

// The caller every repository copies, and the reusable pull request workflow.
const CALLER = 'ankiquest-labels.yml';
const PULL_REQUESTS = 'pr-labels.yml';
const SCAN = 'pr-scan.yml';

// A workflow that adds, removes or creates labels.
const LABELLING = /addLabels|removeLabel|actions\/labeler@|\$GITHUB_REPOSITORY\/labels/;

// Workflows here that apply labels.
function labellingWorkflows(): string[] {
  return fs.readdirSync(workflows).filter(file => /\.ya?ml$/.test(file) && LABELLING.test(read(file)));
}

// Area labels are the top-level keys of this repository's labeler config,
// which the area job of pr-labels.yml requires.
function labelerNames(): string[] {
  const text = fs.readFileSync(path.join(root, '.github', 'labeler.yml'), 'utf8');
  return [...text.matchAll(/^([A-Za-z_][^:\n]*):$/gm)].map(match => match[1]);
}

// The conflict scan, an action so the calling job keeps the name "scan".
const CONFLICT_SCAN = path.join(root, '.github', 'actions', 'conflict-scan', 'action.yml');

// Label names in the shared workflow scripts: constants and add/remove calls.
function workflowNames(): string[] {
  const names: string[] = [];
  const texts = [...labellingWorkflows().map(read), ...[CONFLICT_SCAN, RULE].map(file => fs.readFileSync(file, 'utf8'))];
  for (const text of texts) {
    for (const match of text.matchAll(/(?:[A-Z]+ = |add\(|remove\()'([^']+)'/g)) {
      names.push(match[1]);
    }
  }
  return names;
}

// The github-script body of one job in a workflow, dedented.
function jobScript(file: string, job: string): string {
  const text = read(file);
  const start = text.indexOf(`\n  ${job}:\n`);
  assert.ok(start >= 0, `${file} has no job ${job}`);
  const block = text.slice(start).match(/\n( +)script: \|\n((?:\1  .*\n|\s*\n)+)/);
  assert.ok(block, `${file} job ${job} has no script`);
  const indent = block[1].length + 2;
  return block[2].split('\n').map(line => line.slice(indent)).join('\n');
}

interface Call {action: string; labels: string[]; number?: number}

// An HTTP error as Octokit throws it.
function httpError(status: number, message = `HTTP ${status}`) {
  return Object.assign(new Error(message), {status, response: {headers: {}}});
}
// A review's commit is the pull request's head unless it says otherwise.
interface Review {login: string; state: string; association?: string; commit?: string}

// One pull request as the status script sees it: the event that ran it and
// the pull request and reviews the GitHub API returns.
interface Pull {
  event?: string;
  action: string;
  draft?: boolean;
  state?: string;
  labels?: string[];
  reviews?: Review[];
  fork?: boolean;
  number?: number;
  mergeable?: boolean | null;
}

// Requires the rule from the checkout path the jobs use.
function jobRequire(file: string): unknown {
  assert.ok(file.startsWith(CHECKOUT), `required ${file} outside the AnkiQuest/Infra checkout`);
  return nodeRequire(path.join(root, file.slice(CHECKOUT.length)));
}

const REPO = {owner: 'AnkiQuest', repo: 'test'};
const AUTHOR = 'author';
const HEAD = 'head-sha';

// A pull request and its reviews as the GitHub API returns them.
function pullRequest(pull: Pull, association = 'MEMBER') {
  const labels = (pull.labels ?? []).map(name => ({name}));
  const head = {sha: HEAD, ref: 'feature', repo: {id: pull.fork ? 2 : 1, full_name: pull.fork ? 'someone/test' : 'AnkiQuest/test'}};
  const pr = {
    number: pull.number ?? 1, state: pull.state ?? 'open', draft: pull.draft ?? false, labels, head,
    base: {repo: {id: 1}}, mergeable: pull.mergeable ?? null,
    user: {login: AUTHOR}, author_association: association,
  };
  const reviews = (pull.reviews ?? []).map((review, index) => ({
    id: index, user: {login: review.login}, state: review.state,
    author_association: review.association ?? 'MEMBER', commit_id: review.commit ?? HEAD,
  }));
  return {pr, reviews};
}

// Runs one job's github-script against a fake GitHub API serving `pulls`,
// for an event on the first of them, and returns the label changes it makes.
async function runAll(pulls: Pull[], association = 'MEMBER', options: {
  run?: Record<string, unknown>; eventName?: string; expectedOpen?: number[]; unavailable?: number;
} = {}): Promise<Call[]> {
  const calls: Call[] = [];
  const pull = pulls[0] ?? {action: ''};
  const served = pulls.map(item => pullRequest(item, association));
  const find = (number: number) => served.find(item => item.pr.number === number)!;
  // The fake keeps each pull request's labels, as GitHub does.
  const issues = {
    addLabels: async (args: {issue_number: number; labels: string[]}) => {
      calls.push({action: 'add', labels: args.labels, ...number(args.issue_number)});
      find(args.issue_number).pr.labels.push(...args.labels.map(name => ({name})));
    },
    removeLabel: async (args: {issue_number: number; name: string}) => {
      calls.push({action: 'remove', labels: [args.name], ...number(args.issue_number)});
      const pr = find(args.issue_number).pr;
      pr.labels = pr.labels.filter(label => label.name.toLowerCase() !== args.name.toLowerCase());
    },
  };
  // Calls name their pull request only when the job serves several.
  const number = (issue: number) => (pulls.length > 1 ? {number: issue} : {});
  const api = {
    get: async (args: {pull_number: number}) => {
      assert.ok(!(options.eventName === 'pull_request_review' && pull.fork), 'read-only run called the API');
      if (args.pull_number === options.unavailable) throw httpError(503);
      return {data: structuredClone(find(args.pull_number).pr)};
    },
    list: async (args: {state: string; head?: string}) => {
      assert.equal(args.state, 'all');
      const rows = served.map(item => item.pr).filter(pr => !args.head || args.head === `${pr.head.repo.full_name.split('/')[0]}:${pr.head.ref}`);
      return {data: structuredClone(rows)};
    },
    listReviews: async (args: {pull_number: number}) => ({data: find(args.pull_number).reviews}),
  };
  const paginate = async (method: (args: never) => Promise<{data: unknown[]}>, args: never) => (await method(args)).data;
  const pr = served[0]?.pr;
  const context = {
    repo: REPO, eventName: options.eventName ?? 'workflow_run',
    payload: {action: pull.action, pull_request: structuredClone(pr), workflow_run: {
      path: '.github/workflows/pr-scan.yml', event: pull.event ?? 'pull_request', repository: {id: 1, full_name: 'AnkiQuest/test'},
      pull_requests: pr ? [pr] : [], head_sha: HEAD, head_branch: 'feature',
      head_repository: {id: pr?.head.repo.id, owner: {login: pull.fork ? 'someone' : 'AnkiQuest'}}, ...options.run,
    }},
  };
  const core = {info: () => {}, notice: () => {}, warning: () => {}, setOutput: (key: string, value: string) => {
    assert.equal(key, 'open');
    if (options.expectedOpen) assert.equal(value, options.expectedOpen.join('\n'));
  }};
  const AsyncFunction = Object.getPrototypeOf(async () => {}).constructor;
  const script = jobScript(PULL_REQUESTS, 'reconcile');
  const github = {rest: {issues, pulls: api}, paginate};
  await new AsyncFunction('github', 'context', 'core', 'require', script)(github, context, core, jobRequire);
  return calls;
}

const status = (pull: Pull) => runAll([pull]);

test('labels.json entries are well formed and unique ignoring case', () => {
  const seen = new Set<string>();
  for (const label of labels) {
    assert.deepEqual(Object.keys(label).sort(), ['aliases', 'color', 'description', 'name'], label.name);
    assert.match(label.color, COLOR, label.name);
    assert.ok(label.description.length <= MAX_DESCRIPTION, label.name);
    for (const name of [label.name, ...label.aliases]) {
      const key = name.toLowerCase();
      assert.ok(!seen.has(key), `${name} appears twice`);
      seen.add(key);
    }
  }
});

test('labels.json holds every label the workflows apply, spelled the same', () => {
  const names = new Set(labels.map(label => label.name));
  const used = [...workflowNames(), ...labelerNames(), ...DEPENDABOT];
  assert.ok(workflowNames().length > 0);
  for (const name of used) {
    assert.ok(names.has(name), `${name} is missing from labels.json`);
  }
});

test('the label workflows are reusable and the caller calls each of them', () => {
  const called = [...read(CALLER).matchAll(/AnkiQuest\/Infra\/\.github\/workflows\/(\S+\.yml)@master/g)].map(match => match[1]);
  const reusable = [...labellingWorkflows()].filter(file => file !== CALLER);
  assert.deepEqual([...called].sort(), [...reusable].sort());
  for (const file of reusable) {
    assert.match(read(file), /^on:\n {2}workflow_call:\n/m, file);
  }
});

test('only the read-only workflow emits the required scan check', () => {
  assert.match(read(SCAN), /^\s{2}scan:\n/m);
  assert.match(read(SCAN), /\n    permissions:\n      pull-requests: read\n/);
  assert.doesNotMatch(read(SCAN), /: write\b|secrets\.|checkout@|download-artifact@/);
  assert.doesNotMatch(read(CALLER), /^\s{2}scan:|pull_request_target:/m);
  assert.match(read(CALLER), /uses: AnkiQuest\/Infra\/\.github\/actions\/conflict-scan@master/);
});

// Run the actual read-only job without waiting between simulated API replies.
async function scan(states: (boolean | null)[], options: {event?: string; action?: string; missingPayload?: boolean;
  ref?: string; sha?: string; currentHead?: string} = {}) {
  const context = {
    repo: REPO, eventName: options.event ?? 'pull_request', ref: options.ref ?? 'refs/pull/42/merge',
    sha: options.sha ?? 'merge-sha', payload: {action: options.action ?? 'opened',
      pull_request: options.missingPayload ? undefined : {number: 42, head: {sha: HEAD}}},
  };
  let requests = 0;
  const github = {rest: {pulls: {get: async (target: unknown) => {
    assert.deepEqual(target, {...REPO, pull_number: 42});
    return {data: {number: 42, head: {sha: options.currentHead ?? HEAD}, state: 'open',
      mergeable: states[Math.min(requests++, states.length - 1)], merge_commit_sha: 'merge-sha'}};
  }}}};
  const AsyncFunction = Object.getPrototypeOf(async () => {}).constructor;
  const run = new AsyncFunction('github', 'context', 'core', 'setTimeout', jobScript(SCAN, 'scan'));
  await run(github, context, {info: () => {}}, (resolve: () => void) => resolve());
  return requests;
}

test('the PR scan waits for GitHub and reports true, false and unknown mergeability', async () => {
  assert.equal(await scan([null, true]), 2);
  await assert.rejects(scan([false]), /#42 has merge conflicts/);
  await assert.rejects(scan([null]), /still calculating/);
  assert.equal(await scan([false], {currentHead: 'newer'}), 1);
  assert.equal(await scan([], {action: 'closed', missingPayload: true}), 0);
  assert.equal(await scan([], {event: 'merge_group', missingPayload: true}), 0);
});

test('a fork scan with an empty payload verifies the PR ref and the commit GitHub checked', async () => {
  assert.equal(await scan([null, true], {missingPayload: true}), 2);
  await assert.rejects(scan([false], {missingPayload: true}), /has merge conflicts/);
  await assert.rejects(scan([true], {missingPayload: true, ref: 'refs/heads/something'}), /Missing GitHub pull request/);
  await assert.rejects(scan([true], {missingPayload: true, sha: 'different'}), /different revision/);
});

// The `on:` types of one trigger in the pull request labels workflow; the
// trigger's line may end in a comment, such as a zizmor ignore.
function eventTypes(event: string): string[] {
  const types = read(SCAN).match(new RegExp(`${event}:(?: #.*)?\\n\\s+types: \\[([^\\]]+)\\]`));
  assert.ok(types, `no ${event} types`);
  return types[1].split(/,\s*/);
}

const add = {action: 'add', labels: ['Needs Review']};
const remove = {action: 'remove', labels: ['Needs Review']};
const approved = {login: 'reviewer', state: 'APPROVED'};

test('pull request labels run on every draft, ready, push and review change', () => {
  for (const type of ['opened', 'reopened', 'synchronize', 'ready_for_review', 'converted_to_draft', 'closed']) {
    assert.ok(eventTypes('pull_request').includes(type), type);
  }
  for (const type of ['submitted', 'dismissed']) {
    assert.ok(eventTypes('pull_request_review').includes(type), type);
  }
});

test('Needs Review follows the draft state', async () => {
  assert.deepEqual(await status({action: 'opened'}), [add]);
  assert.deepEqual(await status({action: 'opened', draft: true}), []);

  // A pull request opened as a draft gets the label once it is ready.
  assert.deepEqual(await status({action: 'ready_for_review'}), [add]);
  assert.deepEqual(await status({action: 'ready_for_review', labels: ['needs review']}), []);
  assert.deepEqual(await status({action: 'converted_to_draft', draft: true, labels: ['Needs Review']}), [remove]);
  assert.deepEqual(await status({action: 'closed', state: 'closed', labels: ['Needs Review', 'Has Conflicts']}),
    [remove, {action: 'remove', labels: ['Has Conflicts']}]);
});

test('an approval removes Needs Review', async () => {
  const review = {event: 'pull_request_review', action: 'submitted', labels: ['Needs Review']};
  assert.deepEqual(await status({...review, reviews: [approved]}), [remove]);
  assert.deepEqual(await status({...review, reviews: [{login: 'reviewer', state: 'COMMENTED'}]}), []);

  // A comment after an approval keeps it.
  assert.deepEqual(await status({...review, reviews: [approved, {login: 'reviewer', state: 'COMMENTED'}]}), [remove]);

  // An approved pull request opened or reopened gets no label.
  assert.deepEqual(await status({action: 'reopened', reviews: [approved]}), []);
});

test('only an approval by another member counts', async () => {
  const review = {event: 'pull_request_review', action: 'submitted', labels: ['Needs Review']};
  assert.deepEqual(await status({...review, reviews: [{login: AUTHOR, state: 'APPROVED'}]}), []);
  assert.deepEqual(await status({...review, reviews: [{login: 'visitor', state: 'APPROVED', association: 'NONE'}]}), []);
  assert.deepEqual(await status({...review, reviews: [{login: 'reviewer', state: 'APPROVED', association: 'COLLABORATOR'}]}), [remove]);
});

test('a push keeps an approval that was not dismissed', async () => {
  assert.deepEqual(await status({action: 'synchronize', reviews: [approved]}), []);
  assert.deepEqual(await status({action: 'synchronize', labels: ['Needs Review'], reviews: [approved]}), [remove]);

  // Branch protection dismisses stale approvals by setting their state.
  assert.deepEqual(await status({action: 'synchronize', reviews: [{login: 'reviewer', state: 'DISMISSED'}]}), [add]);
  assert.deepEqual(await status({event: 'pull_request_review', action: 'dismissed', reviews: [{login: 'reviewer', state: 'DISMISSED'}]}), [add]);
  assert.deepEqual(await status({action: 'synchronize'}), [add]);
});

test('changes requested on the current head wait on the author', async () => {
  const review = {event: 'pull_request_review', action: 'submitted'};
  const changes = {login: 'other', state: 'CHANGES_REQUESTED'};
  assert.deepEqual(await status({...review, reviews: [changes]}), []);
  assert.deepEqual(await status({...review, labels: ['Needs Review'], reviews: [changes]}), [remove]);

  // A change request after the last approval outweighs it.
  assert.deepEqual(await status({...review, labels: ['Needs Review'], reviews: [approved, changes]}), [remove]);

  // An approval after a change request approves.
  assert.deepEqual(await status({...review, labels: ['Needs Review'], reviews: [changes, approved]}), [remove]);
  const asked = {login: 'reviewer', state: 'CHANGES_REQUESTED'};
  assert.deepEqual(await status({...review, labels: ['Needs Review'], reviews: [asked, approved]}), [remove]);
});

test('a push after a change request needs review again', async () => {
  const older = {login: 'other', state: 'CHANGES_REQUESTED', commit: 'older-sha'};
  assert.deepEqual(await status({action: 'synchronize', reviews: [older]}), [add]);
  assert.deepEqual(await status({action: 'synchronize', reviews: [approved, older]}), [add]);

  // One member's change request on the head is enough to wait on the author.
  const current = {login: 'reviewer', state: 'CHANGES_REQUESTED'};
  assert.deepEqual(await status({action: 'synchronize', labels: ['Needs Review'], reviews: [older, current]}), [remove]);
});

test('only a change request by another member waits on the author', async () => {
  const review = {event: 'pull_request_review', action: 'submitted'};
  assert.deepEqual(await status({...review, reviews: [{login: AUTHOR, state: 'CHANGES_REQUESTED'}]}), [add]);
  assert.deepEqual(await status({...review, reviews: [{login: 'visitor', state: 'CHANGES_REQUESTED', association: 'NONE'}]}), [add]);

  // A dismissed change request, or a comment after it, is no change request.
  const asked = {login: 'other', state: 'CHANGES_REQUESTED'};
  assert.deepEqual(await status({...review, reviews: [{login: 'other', state: 'DISMISSED'}]}), [add]);
  assert.deepEqual(await status({...review, labels: ['Needs Review'], reviews: [asked, {login: 'other', state: 'COMMENTED'}]}), [remove]);
});

test('draft and closed pull requests never keep Needs Review', async () => {
  assert.deepEqual(await status({action: 'synchronize', draft: true, labels: ['Needs Review']}), [remove]);
  assert.deepEqual(await status({event: 'pull_request_review', action: 'submitted', state: 'closed', labels: ['Needs Review']}),
    [remove]);
});

test('a trusted completion updates a fork review while a legacy read-only review cannot write', async () => {
  const review = {event: 'pull_request_review', action: 'submitted', fork: true, labels: ['Needs Review']};
  assert.deepEqual(await status({...review, reviews: [approved]}), [remove]);
  assert.deepEqual(await runAll([{...review, reviews: [approved]}], 'MEMBER', {eventName: 'pull_request_review'}), []);
  assert.deepEqual(await status({action: 'synchronize', fork: true, labels: ['Needs Review'], reviews: [approved]}), [remove]);
});

test('New contributor goes on a newcomer\'s first pull request', async () => {
  const pull = {action: 'opened', labels: ['Needs Review']};
  assert.deepEqual(await runAll([pull], 'FIRST_TIME_CONTRIBUTOR'), [{action: 'add', labels: ['New contributor']}]);
  assert.deepEqual(await runAll([pull], 'MEMBER'), []);
});

test('a fork run without a linked PR uses its exact repository, branch and commit', async () => {
  const fork = {number: 7, action: 'opened', fork: true, mergeable: false, labels: ['Needs Review']};
  const other = {number: 8, action: 'opened'};
  assert.deepEqual(await runAll([fork, other], 'MEMBER', {run: {pull_requests: []}, expectedOpen: [7]}),
    [{action: 'add', labels: ['Has Conflicts'], number: 7}]);
  for (const run of [
    {pull_requests: [], head_sha: 'older'}, {pull_requests: [], head_repository: null},
    {path: '.github/workflows/other.yml'}, {event: 'push'}, {repository: {id: 2, full_name: 'someone/test'}},
  ]) {
    assert.deepEqual(await runAll([fork, other], 'MEMBER', {run, expectedOpen: []}), []);
  }
});

test('reopening a clean PR removes its old conflict label and selects it for area labels', async () => {
  const pull = {number: 11, action: 'reopened', mergeable: true, labels: ['Needs Review', 'Has Conflicts']};
  assert.deepEqual(await runAll([pull], 'MEMBER', {expectedOpen: [11]}), [{action: 'remove', labels: ['Has Conflicts']}]);
  assert.deepEqual(await runAll([{...pull, state: 'closed', action: 'closed'}], 'MEMBER', {expectedOpen: []}),
    [remove, {action: 'remove', labels: ['Has Conflicts']}]);
});

test('no label run is ever cancelled by a concurrency group', () => {
  // GitHub cancels queued runs of a group even without cancel-in-progress,
  // and a cancelled run stays on the head commit as a failed check.
  for (const file of labellingWorkflows()) {
    assert.doesNotMatch(read(file), /^\s*concurrency:/m, file);
  }
  assert.doesNotMatch(fs.readFileSync(CONFLICT_SCAN, 'utf8'), /concurrency:/);
});

// The state of one pull request under the rule.
const state = (pull: Pull) => {
  const {pr, reviews} = pullRequest(pull);
  return reviewState(pr, reviews);
};

test('reviewState names every state a pull request can be in', () => {
  const changes = {login: 'other', state: 'CHANGES_REQUESTED'};
  assert.equal(state({action: '', state: 'closed', reviews: [changes]}), State.CLOSED);
  assert.equal(state({action: '', draft: true, reviews: [approved]}), State.DRAFT);
  assert.equal(state({action: '', reviews: [approved]}), State.APPROVED);
  assert.equal(state({action: '', reviews: [changes]}), State.WAITING_ON_AUTHOR);
  assert.equal(state({action: ''}), State.NEEDS_REVIEW);
  assert.deepEqual(Object.values(State).sort(), ['approved', 'closed', 'draft', 'needs_review', 'waiting_on_author']);
});

test('reviewState moves between review states as reviews and pushes come in', () => {
  const changes = {login: 'other', state: 'CHANGES_REQUESTED'};
  const pushed = {...changes, commit: 'older-sha'};

  // Opened, changes requested, pushed, approved.
  assert.equal(state({action: ''}), State.NEEDS_REVIEW);
  assert.equal(state({action: '', reviews: [changes]}), State.WAITING_ON_AUTHOR);
  assert.equal(state({action: '', reviews: [pushed]}), State.NEEDS_REVIEW);
  assert.equal(state({action: '', reviews: [pushed, approved]}), State.APPROVED);

  // An approval, then changes requested by another member, then a push.
  assert.equal(state({action: '', reviews: [approved, changes]}), State.WAITING_ON_AUTHOR);
  assert.equal(state({action: '', reviews: [approved, pushed]}), State.NEEDS_REVIEW);

  // A dismissed approval or change request no longer counts.
  assert.equal(state({action: '', reviews: [{login: 'reviewer', state: 'DISMISSED'}]}), State.NEEDS_REVIEW);
  assert.equal(state({action: '', reviews: [changes, {login: 'other', state: 'DISMISSED'}]}), State.NEEDS_REVIEW);

  // Closing and drafting win over any review.
  assert.equal(state({action: '', state: 'closed', reviews: [approved]}), State.CLOSED);
  assert.equal(state({action: '', draft: true, reviews: [changes]}), State.DRAFT);
});

test('the sweep repairs open pull requests and missed closes', async () => {
  const sweep = (pulls: Pull[]) => runAll(pulls, 'MEMBER', {eventName: 'schedule', expectedOpen: [103, 104, 105, 106, 107]});
  const changes = {login: 'other', state: 'CHANGES_REQUESTED'};
  assert.deepEqual(await sweep([
    // Approved under an older rule, still labelled.
    {action: '', number: 103, labels: ['Needs Review'], reviews: [approved]},
    // Waiting on its author.
    {action: '', number: 104, labels: ['Needs Review'], reviews: [changes]},
    // Missing its label, from a fork.
    {action: '', number: 105, fork: true},
    // Already right.
    {action: '', number: 106, labels: ['Needs Review']},
    {action: '', number: 107, draft: true},
    // Closed while the event workflow was unavailable.
    {action: '', number: 108, state: 'closed', labels: ['Needs Review']},
  ]), [
    {...remove, number: 103},
    {...remove, number: 104},
    {...add, number: 105},
    {...remove, number: 108},
  ]);
});

test('the caller sweeps on schedule and workflow_dispatch', () => {
  const job = read(CALLER).match(/\n {2}pull-requests:\n((?: {4}.*\n| {6}.*\n)+)/);
  assert.ok(job, `${CALLER} has no job pull-requests`);
  assert.match(read(CALLER), /workflow_run:.*\n    workflows: \[Pull request scan\]\n    types: \[completed\]/);
  for (const event of ['pull_request', 'pull_request_review', 'schedule', 'workflow_dispatch']) assert.ok(job[1].includes(`"${event}"`));
  assert.match(job[1], /pull-requests: write/);
  assert.match(read(PULL_REQUESTS), /pr-number: \$\{\{ steps\.pulls\.outputs\.open \}\}/);
  assert.match(read(PULL_REQUESTS), /sync-labels: true/);
  // Reviews change no paths, so the area labels skip them in both forms.
  assert.match(read(PULL_REQUESTS), /github\.event_name != 'pull_request_review'/);
  assert.match(read(PULL_REQUESTS), /github\.event\.workflow_run\.event != 'pull_request_review'/);
});

test('one temporarily unavailable pull request leaves the rest of the sweep running', async () => {
  const pulls = [{action: '', number: 10}, {action: '', number: 11}];
  assert.deepEqual(await runAll(pulls, 'MEMBER', {eventName: 'workflow_dispatch', unavailable: 10, expectedOpen: [11]}),
    [{...add, number: 11}]);
});

test('the label jobs load their scripts from AnkiQuest/Infra, never pull request code', () => {
  const text = read(PULL_REQUESTS);
  const checkouts = [...text.matchAll(/uses: actions\/checkout@\S+.*\n {8}with:\n((?: {10}.*\n)+)/g)];
  assert.equal(checkouts.length, 1);
  assert.match(checkouts[0][1], /repository: AnkiQuest\/Infra\n/);
  assert.match(checkouts[0][1], /ref: master\n/);
  assert.match(checkouts[0][1], /path: ankiquest-dev\n/);
  assert.match(checkouts[0][1], /persist-credentials: false\n/);
  assert.match(checkouts[0][1], /sparse-checkout: \.github\/scripts\/\n/);
  assert.doesNotMatch(text, /uses: actions\/(?:download-artifact|cache)@/);
  assert.match(jobScript(PULL_REQUESTS, 'reconcile'), /require\('\.\/ankiquest-dev\/\.github\/scripts\/pr-label-events\.ts'\)/);
});

// A fake GitHub API for one pull request whose label calls fail as `fail`
// says, and the calls and warnings a sync makes against it.
function flaky(labels: string[], fail: (call: number) => Error | null) {
  const pr = {...pullRequest({action: '', labels}).pr};
  const calls: string[] = [];
  const warnings: string[] = [];
  const attempt = (action: string, apply: () => void) => {
    calls.push(action);
    const error = fail(calls.length);
    if (error) {
      throw error;
    }
    apply();
  };
  const github = {
    rest: {
      issues: {
        addLabels: async (args: {labels: string[]}) =>
          attempt('add', () => pr.labels.push(...args.labels.map(name => ({name})))),
        removeLabel: async (args: {name: string}) =>
          attempt('remove', () => { pr.labels = pr.labels.filter(label => label.name !== args.name); }),
      },
      pulls: {get: async () => ({data: structuredClone(pr)}), listReviews: async () => ({data: []})},
    },
    paginate: async (method: () => Promise<{data: unknown[]}>) => (await method()).data,
  };
  const core = {info: () => {}, warning: (text: string) => warnings.push(text)};
  const sync = () => syncLabels({github, core, ...REPO, pr: structuredClone(pr)});
  return {pr, calls, warnings, sync};
}

test('a 5xx that outlasts the retries is a warning, and the next pass retries it', async () => {
  // The first add fails, the second pass reads the pull request again and
  // adds the label.
  const once = flaky([], call => (call === 1 ? httpError(500) : null));
  assert.equal(await once.sync(), State.NEEDS_REVIEW);
  assert.deepEqual(once.calls, ['add', 'add']);
  assert.deepEqual(once.pr.labels, [{name: 'Needs Review'}]);

  // A failure on every pass leaves the job green, with a warning.
  const always = flaky([], () => httpError(502));
  assert.equal(await always.sync(), State.NEEDS_REVIEW);
  assert.equal(always.calls.length, MAX_PASSES);
  assert.ok(always.warnings.some(text => /not settled/.test(text)));
});

test('a label already removed or added is no failure', async () => {
  // Another run removed it between the read and the call.
  const gone = flaky(['Needs Review'], () => {
    gone.pr.labels = [];
    return httpError(404);
  });
  gone.pr.draft = true;
  assert.equal(await gone.sync(), State.DRAFT);
  assert.deepEqual(gone.calls, ['remove']);
  assert.deepEqual(gone.warnings, []);

  const there = await addLabel({
    github: {rest: {issues: {addLabels: async () => { throw httpError(422); }}}},
    core: {info: () => {}}, ...REPO, issue_number: 1, labels: [], name: 'Needs Review',
  });
  assert.equal(there, Outcome.STALE);
});

test('other errors still fail the job', async () => {
  const denied = flaky([], () => httpError(403, 'Resource not accessible by integration'));
  await assert.rejects(denied.sync(), /not accessible/);
});

test('a secondary rate limit is waited out', {timeout: 5000}, async (t) => {
  t.mock.timers.enable({apis: ['setTimeout']});
  let tries = 0;
  const github = {rest: {issues: {removeLabel: async () => {
    tries++;
    if (tries === 1) {
      throw Object.assign(httpError(403, 'You have exceeded a secondary rate limit'), {response: {headers: {'retry-after': '1'}}});
    }
  }}}};
  const pending = removeLabel({github, core: {info: () => {}}, ...REPO, issue_number: 1, labels: [{name: 'x'}], name: 'x'});
  await new Promise(resolve => setImmediate(resolve));
  t.mock.timers.tick(1000);
  assert.equal(await pending, Outcome.CHANGED);
  assert.equal(tries, 2);
});

test('an overlapping run that read an older state corrects itself', async () => {
  // This run read the pull request before it was approved; by the time it
  // labels, it is approved. Its second pass reads the approval and removes
  // the label it added.
  const {pr} = pullRequest({action: ''});
  let reads = 0;
  const calls: string[] = [];
  const github = {
    rest: {
      issues: {
        addLabels: async (args: {labels: string[]}) => { calls.push('add'); pr.labels.push(...args.labels.map(name => ({name}))); },
        removeLabel: async (args: {name: string}) => { calls.push('remove'); pr.labels = pr.labels.filter(label => label.name !== args.name); },
      },
      pulls: {get: async () => ({data: structuredClone(pr)}), listReviews: async () => ({data: reads++ === 0 ? [] : pullRequest({action: '', reviews: [approved]}).reviews})},
    },
    paginate: async (method: () => Promise<{data: unknown[]}>) => (await method()).data,
  };
  const result = await syncLabels({github, core: {info: () => {}, warning: () => {}}, ...REPO, pr: structuredClone(pr)});
  assert.equal(result, State.APPROVED);
  assert.deepEqual(calls, ['add', 'remove']);
  assert.deepEqual(pr.labels, []);
});

test('the label jobs make their label calls through labels.ts', () => {
  // Direct calls would fail the job on a 5xx or a label already changed.
  const texts = [...labellingWorkflows().map(read), fs.readFileSync(CONFLICT_SCAN, 'utf8'), fs.readFileSync(RULE, 'utf8')];
  for (const text of texts) {
    assert.doesNotMatch(text, /rest\.issues\.(addLabels|removeLabel)\(/);
  }
  assert.match(fs.readFileSync(CONFLICT_SCAN, 'utf8'), /LABELS_SCRIPT: \$\{\{ github\.action_path \}\}\/\.\.\/\.\.\/scripts\/labels\.ts/);
});
=======
// The shared label set in labels.json is valid and holds every label the
// reusable workflows and Dependabot apply. needs-review.ts keeps "Needs
// Review" on pull requests that wait on a reviewer, from the status and sweep
// jobs; labels.ts makes the label calls every label job shares. The caller,
// ankiquest-labels.yml, is the one every repository copies.
import assert from 'node:assert/strict';
import {test} from 'node:test';
import {createRequire} from 'node:module';
import fs from 'node:fs';
import path from 'node:path';

interface Label {name: string; color: string; description: string; aliases: string[]}

const root = path.resolve(import.meta.dirname, '..');
const workflows = path.join(root, '.github', 'workflows');
const read = (file: string) => fs.readFileSync(path.join(workflows, file), 'utf8');
const labels = JSON.parse(fs.readFileSync(path.join(root, 'labels.json'), 'utf8')) as Label[];

// The rule, and where the jobs check it out: AnkiQuest/Infra's master in
// ./ankiquest-dev of the calling repository.
const RULE = path.join(root, '.github', 'scripts', 'needs-review.ts');
const CHECKOUT = './ankiquest-dev/';
const nodeRequire = createRequire(import.meta.url);
const {MAX_PASSES, State, reviewState, syncLabels} = nodeRequire(RULE);
const CALLS = path.join(root, '.github', 'scripts', 'labels.ts');
const {Outcome, addLabel, removeLabel} = nodeRequire(CALLS);

// GitHub's limits for a label, and the labels Dependabot adds by default for
// the ecosystems in .github/dependabot.yml.
const COLOR = /^[0-9a-f]{6}$/;
const MAX_DESCRIPTION = 100;
const DEPENDABOT = ['dependencies', 'rust', 'github_actions'];

// The caller every repository copies, and the reusable pull request workflow.
const CALLER = 'ankiquest-labels.yml';
const PULL_REQUESTS = 'pr-labels.yml';
const SCAN = 'pr-scan.yml';

// A workflow that adds, removes or creates labels.
const LABELLING = /addLabels|removeLabel|actions\/labeler@|\$GITHUB_REPOSITORY\/labels/;

// Workflows here that apply labels.
function labellingWorkflows(): string[] {
  return fs.readdirSync(workflows).filter(file => /\.ya?ml$/.test(file) && LABELLING.test(read(file)));
}

// Area labels are the top-level keys of this repository's labeler config,
// which the area job of pr-labels.yml requires.
function labelerNames(): string[] {
  const text = fs.readFileSync(path.join(root, '.github', 'labeler.yml'), 'utf8');
  return [...text.matchAll(/^([A-Za-z_][^:\n]*):$/gm)].map(match => match[1]);
}

// The conflict scan, an action so the calling job keeps the name "scan".
const CONFLICT_SCAN = path.join(root, '.github', 'actions', 'conflict-scan', 'action.yml');
// The read-only PR scan's script, an action so every caller shares one copy.
const PR_SCAN = path.join(root, '.github', 'actions', 'pr-scan', 'action.yml');

// Label names in the shared workflow scripts: constants and add/remove calls.
function workflowNames(): string[] {
  const names: string[] = [];
  const texts = [...labellingWorkflows().map(read), ...[CONFLICT_SCAN, RULE].map(file => fs.readFileSync(file, 'utf8'))];
  for (const text of texts) {
    for (const match of text.matchAll(/(?:[A-Z]+ = |add\(|remove\()'([^']+)'/g)) {
      names.push(match[1]);
    }
  }
  return names;
}

// The github-script body of one job in a workflow, dedented.
function jobScript(file: string, job: string): string {
  const text = read(file);
  const start = text.indexOf(`\n  ${job}:\n`);
  assert.ok(start >= 0, `${file} has no job ${job}`);
  const block = text.slice(start).match(/\n( +)script: \|\n((?:\1  .*\n|\s*\n)+)/);
  assert.ok(block, `${file} job ${job} has no script`);
  const indent = block[1].length + 2;
  return block[2].split('\n').map(line => line.slice(indent)).join('\n');
}

// The github-script body of a composite action, dedented.
function actionScript(file: string): string {
  const text = fs.readFileSync(file, 'utf8');
  const block = text.match(/\n( +)script: \|\n((?:\1  .*\n|\s*\n)+)/);
  assert.ok(block, `${file} has no script`);
  const indent = block[1].length + 2;
  return block[2].split('\n').map(line => line.slice(indent)).join('\n');
}

interface Call {action: string; labels: string[]; number?: number}

// An HTTP error as Octokit throws it.
function httpError(status: number, message = `HTTP ${status}`) {
  return Object.assign(new Error(message), {status, response: {headers: {}}});
}
// A review's commit is the pull request's head unless it says otherwise.
interface Review {login: string; state: string; association?: string; commit?: string}

// One pull request as the status script sees it: the event that ran it and
// the pull request and reviews the GitHub API returns.
interface Pull {
  event?: string;
  action: string;
  draft?: boolean;
  state?: string;
  labels?: string[];
  reviews?: Review[];
  fork?: boolean;
  number?: number;
  mergeable?: boolean | null;
}

// Requires the rule from the checkout path the jobs use.
function jobRequire(file: string): unknown {
  assert.ok(file.startsWith(CHECKOUT), `required ${file} outside the AnkiQuest/Infra checkout`);
  return nodeRequire(path.join(root, file.slice(CHECKOUT.length)));
}

const REPO = {owner: 'AnkiQuest', repo: 'test'};
const AUTHOR = 'author';
const HEAD = 'head-sha';

// A pull request and its reviews as the GitHub API returns them.
function pullRequest(pull: Pull, association = 'MEMBER') {
  const labels = (pull.labels ?? []).map(name => ({name}));
  const head = {sha: HEAD, ref: 'feature', repo: {id: pull.fork ? 2 : 1, full_name: pull.fork ? 'someone/test' : 'AnkiQuest/test'}};
  const pr = {
    number: pull.number ?? 1, state: pull.state ?? 'open', draft: pull.draft ?? false, labels, head,
    base: {repo: {id: 1}}, mergeable: pull.mergeable ?? null,
    user: {login: AUTHOR}, author_association: association,
  };
  const reviews = (pull.reviews ?? []).map((review, index) => ({
    id: index, user: {login: review.login}, state: review.state,
    author_association: review.association ?? 'MEMBER', commit_id: review.commit ?? HEAD,
  }));
  return {pr, reviews};
}

// Runs one job's github-script against a fake GitHub API serving `pulls`,
// for an event on the first of them, and returns the label changes it makes.
async function runAll(pulls: Pull[], association = 'MEMBER', options: {
  run?: Record<string, unknown>; eventName?: string; expectedOpen?: number[]; unavailable?: number;
} = {}): Promise<Call[]> {
  const calls: Call[] = [];
  const pull = pulls[0] ?? {action: ''};
  const served = pulls.map(item => pullRequest(item, association));
  const find = (number: number) => served.find(item => item.pr.number === number)!;
  // The fake keeps each pull request's labels, as GitHub does.
  const issues = {
    addLabels: async (args: {issue_number: number; labels: string[]}) => {
      calls.push({action: 'add', labels: args.labels, ...number(args.issue_number)});
      find(args.issue_number).pr.labels.push(...args.labels.map(name => ({name})));
    },
    removeLabel: async (args: {issue_number: number; name: string}) => {
      calls.push({action: 'remove', labels: [args.name], ...number(args.issue_number)});
      const pr = find(args.issue_number).pr;
      pr.labels = pr.labels.filter(label => label.name.toLowerCase() !== args.name.toLowerCase());
    },
  };
  // Calls name their pull request only when the job serves several.
  const number = (issue: number) => (pulls.length > 1 ? {number: issue} : {});
  const api = {
    get: async (args: {pull_number: number}) => {
      assert.ok(!(options.eventName === 'pull_request_review' && pull.fork), 'read-only run called the API');
      if (args.pull_number === options.unavailable) throw httpError(503);
      return {data: structuredClone(find(args.pull_number).pr)};
    },
    list: async (args: {state: string; head?: string}) => {
      assert.equal(args.state, 'all');
      const rows = served.map(item => item.pr).filter(pr => !args.head || args.head === `${pr.head.repo.full_name.split('/')[0]}:${pr.head.ref}`);
      return {data: structuredClone(rows)};
    },
    listReviews: async (args: {pull_number: number}) => ({data: find(args.pull_number).reviews}),
  };
  const paginate = async (method: (args: never) => Promise<{data: unknown[]}>, args: never) => (await method(args)).data;
  const pr = served[0]?.pr;
  const context = {
    repo: REPO, eventName: options.eventName ?? 'workflow_run',
    payload: {action: pull.action, pull_request: structuredClone(pr), workflow_run: {
      path: '.github/workflows/pr-scan.yml', event: pull.event ?? 'pull_request', repository: {id: 1, full_name: 'AnkiQuest/test'},
      pull_requests: pr ? [pr] : [], head_sha: HEAD, head_branch: 'feature',
      head_repository: {id: pr?.head.repo.id, owner: {login: pull.fork ? 'someone' : 'AnkiQuest'}}, ...options.run,
    }},
  };
  const core = {info: () => {}, notice: () => {}, warning: () => {}, setOutput: (key: string, value: string) => {
    assert.equal(key, 'open');
    if (options.expectedOpen) assert.equal(value, options.expectedOpen.join('\n'));
  }};
  const AsyncFunction = Object.getPrototypeOf(async () => {}).constructor;
  const script = jobScript(PULL_REQUESTS, 'reconcile');
  const github = {rest: {issues, pulls: api}, paginate};
  await new AsyncFunction('github', 'context', 'core', 'require', script)(github, context, core, jobRequire);
  return calls;
}

const status = (pull: Pull) => runAll([pull]);

test('labels.json entries are well formed and unique ignoring case', () => {
  const seen = new Set<string>();
  for (const label of labels) {
    assert.deepEqual(Object.keys(label).sort(), ['aliases', 'color', 'description', 'name'], label.name);
    assert.match(label.color, COLOR, label.name);
    assert.ok(label.description.length <= MAX_DESCRIPTION, label.name);
    for (const name of [label.name, ...label.aliases]) {
      const key = name.toLowerCase();
      assert.ok(!seen.has(key), `${name} appears twice`);
      seen.add(key);
    }
  }
});

test('labels.json holds every label the workflows apply, spelled the same', () => {
  const names = new Set(labels.map(label => label.name));
  const used = [...workflowNames(), ...labelerNames(), ...DEPENDABOT];
  assert.ok(workflowNames().length > 0);
  for (const name of used) {
    assert.ok(names.has(name), `${name} is missing from labels.json`);
  }
});

test('the label workflows are reusable and the caller calls each of them', () => {
  const called = [...read(CALLER).matchAll(/AnkiQuest\/Infra\/\.github\/workflows\/(\S+\.yml)@master/g)].map(match => match[1]);
  const reusable = [...labellingWorkflows()].filter(file => file !== CALLER);
  assert.deepEqual([...called].sort(), [...reusable].sort());
  for (const file of reusable) {
    assert.match(read(file), /^on:\n {2}workflow_call:\n/m, file);
  }
});

test('only the read-only workflow emits the required scan check', () => {
  assert.match(read(SCAN), /^\s{2}scan:\n/m);
  assert.match(read(SCAN), /\n    permissions:\n      pull-requests: read\n/);
  assert.doesNotMatch(read(SCAN), /: write\b|secrets\.|checkout@|download-artifact@/);
  assert.doesNotMatch(read(CALLER), /^\s{2}scan:|pull_request_target:/m);
  assert.match(read(CALLER), /uses: AnkiQuest\/Infra\/\.github\/actions\/conflict-scan@master/);
  // The mergeability script lives once in the shared action; Infra's own
  // workflow keeps a copy only until the action is on master, and the test
  // below keeps the two identical so the switch stays one line.
  assert.doesNotMatch(actionScript(PR_SCAN), /secrets\.|checkout@/);
});

// Run the actual read-only job without waiting between simulated API replies.
async function scan(states: (boolean | null)[], options: {event?: string; action?: string; missingPayload?: boolean;
  ref?: string; sha?: string; currentHead?: string} = {}) {
  const context = {
    repo: REPO, eventName: options.event ?? 'pull_request', ref: options.ref ?? 'refs/pull/42/merge',
    sha: options.sha ?? 'merge-sha', payload: {action: options.action ?? 'opened',
      pull_request: options.missingPayload ? undefined : {number: 42, head: {sha: HEAD}}},
  };
  let requests = 0;
  const github = {rest: {pulls: {get: async (target: unknown) => {
    assert.deepEqual(target, {...REPO, pull_number: 42});
    return {data: {number: 42, head: {sha: options.currentHead ?? HEAD}, state: 'open',
      mergeable: states[Math.min(requests++, states.length - 1)], merge_commit_sha: 'merge-sha'}};
  }}}};
  const AsyncFunction = Object.getPrototypeOf(async () => {}).constructor;
  const run = new AsyncFunction('github', 'context', 'core', 'setTimeout', jobScript(SCAN, 'scan'));
  await run(github, context, {info: () => {}}, (resolve: () => void) => resolve());
  return requests;
}

test('the shared scan action and the workflow script never drift apart', () => {
  assert.equal(actionScript(PR_SCAN), jobScript(SCAN, 'scan'));
});

test('the PR scan waits for GitHub and reports true, false and unknown mergeability', async () => {
  assert.equal(await scan([null, true]), 2);
  await assert.rejects(scan([false]), /#42 has merge conflicts/);
  await assert.rejects(scan([null]), /still calculating/);
  assert.equal(await scan([false], {currentHead: 'newer'}), 1);
  assert.equal(await scan([], {action: 'closed', missingPayload: true}), 0);
  assert.equal(await scan([], {event: 'merge_group', missingPayload: true}), 0);
});

test('a fork scan with an empty payload verifies the PR ref and the commit GitHub checked', async () => {
  assert.equal(await scan([null, true], {missingPayload: true}), 2);
  await assert.rejects(scan([false], {missingPayload: true}), /has merge conflicts/);
  await assert.rejects(scan([true], {missingPayload: true, ref: 'refs/heads/something'}), /Missing GitHub pull request/);
  await assert.rejects(scan([true], {missingPayload: true, sha: 'different'}), /different revision/);
});

// The `on:` types of one trigger in the pull request labels workflow; the
// trigger's line may end in a comment, such as a zizmor ignore.
function eventTypes(event: string): string[] {
  const types = read(SCAN).match(new RegExp(`${event}:(?: #.*)?\\n\\s+types: \\[([^\\]]+)\\]`));
  assert.ok(types, `no ${event} types`);
  return types[1].split(/,\s*/);
}

const add = {action: 'add', labels: ['Needs Review']};
const remove = {action: 'remove', labels: ['Needs Review']};
const approved = {login: 'reviewer', state: 'APPROVED'};

test('pull request labels run on every draft, ready, push and review change', () => {
  for (const type of ['opened', 'reopened', 'synchronize', 'ready_for_review', 'converted_to_draft', 'closed']) {
    assert.ok(eventTypes('pull_request').includes(type), type);
  }
  for (const type of ['submitted', 'dismissed']) {
    assert.ok(eventTypes('pull_request_review').includes(type), type);
  }
});

test('Needs Review follows the draft state', async () => {
  assert.deepEqual(await status({action: 'opened'}), [add]);
  assert.deepEqual(await status({action: 'opened', draft: true}), []);

  // A pull request opened as a draft gets the label once it is ready.
  assert.deepEqual(await status({action: 'ready_for_review'}), [add]);
  assert.deepEqual(await status({action: 'ready_for_review', labels: ['needs review']}), []);
  assert.deepEqual(await status({action: 'converted_to_draft', draft: true, labels: ['Needs Review']}), [remove]);
  assert.deepEqual(await status({action: 'closed', state: 'closed', labels: ['Needs Review', 'Has Conflicts']}),
    [remove, {action: 'remove', labels: ['Has Conflicts']}]);
});

test('an approval removes Needs Review', async () => {
  const review = {event: 'pull_request_review', action: 'submitted', labels: ['Needs Review']};
  assert.deepEqual(await status({...review, reviews: [approved]}), [remove]);
  assert.deepEqual(await status({...review, reviews: [{login: 'reviewer', state: 'COMMENTED'}]}), []);

  // A comment after an approval keeps it.
  assert.deepEqual(await status({...review, reviews: [approved, {login: 'reviewer', state: 'COMMENTED'}]}), [remove]);

  // An approved pull request opened or reopened gets no label.
  assert.deepEqual(await status({action: 'reopened', reviews: [approved]}), []);
});

test('only an approval by another member counts', async () => {
  const review = {event: 'pull_request_review', action: 'submitted', labels: ['Needs Review']};
  assert.deepEqual(await status({...review, reviews: [{login: AUTHOR, state: 'APPROVED'}]}), []);
  assert.deepEqual(await status({...review, reviews: [{login: 'visitor', state: 'APPROVED', association: 'NONE'}]}), []);
  assert.deepEqual(await status({...review, reviews: [{login: 'reviewer', state: 'APPROVED', association: 'COLLABORATOR'}]}), [remove]);
});

test('a push keeps an approval that was not dismissed', async () => {
  assert.deepEqual(await status({action: 'synchronize', reviews: [approved]}), []);
  assert.deepEqual(await status({action: 'synchronize', labels: ['Needs Review'], reviews: [approved]}), [remove]);

  // Branch protection dismisses stale approvals by setting their state.
  assert.deepEqual(await status({action: 'synchronize', reviews: [{login: 'reviewer', state: 'DISMISSED'}]}), [add]);
  assert.deepEqual(await status({event: 'pull_request_review', action: 'dismissed', reviews: [{login: 'reviewer', state: 'DISMISSED'}]}), [add]);
  assert.deepEqual(await status({action: 'synchronize'}), [add]);
});

test('changes requested on the current head wait on the author', async () => {
  const review = {event: 'pull_request_review', action: 'submitted'};
  const changes = {login: 'other', state: 'CHANGES_REQUESTED'};
  assert.deepEqual(await status({...review, reviews: [changes]}), []);
  assert.deepEqual(await status({...review, labels: ['Needs Review'], reviews: [changes]}), [remove]);

  // A change request after the last approval outweighs it.
  assert.deepEqual(await status({...review, labels: ['Needs Review'], reviews: [approved, changes]}), [remove]);

  // An approval after a change request approves.
  assert.deepEqual(await status({...review, labels: ['Needs Review'], reviews: [changes, approved]}), [remove]);
  const asked = {login: 'reviewer', state: 'CHANGES_REQUESTED'};
  assert.deepEqual(await status({...review, labels: ['Needs Review'], reviews: [asked, approved]}), [remove]);
});

test('a push after a change request needs review again', async () => {
  const older = {login: 'other', state: 'CHANGES_REQUESTED', commit: 'older-sha'};
  assert.deepEqual(await status({action: 'synchronize', reviews: [older]}), [add]);
  assert.deepEqual(await status({action: 'synchronize', reviews: [approved, older]}), [add]);

  // One member's change request on the head is enough to wait on the author.
  const current = {login: 'reviewer', state: 'CHANGES_REQUESTED'};
  assert.deepEqual(await status({action: 'synchronize', labels: ['Needs Review'], reviews: [older, current]}), [remove]);
});

test('only a change request by another member waits on the author', async () => {
  const review = {event: 'pull_request_review', action: 'submitted'};
  assert.deepEqual(await status({...review, reviews: [{login: AUTHOR, state: 'CHANGES_REQUESTED'}]}), [add]);
  assert.deepEqual(await status({...review, reviews: [{login: 'visitor', state: 'CHANGES_REQUESTED', association: 'NONE'}]}), [add]);

  // A dismissed change request, or a comment after it, is no change request.
  const asked = {login: 'other', state: 'CHANGES_REQUESTED'};
  assert.deepEqual(await status({...review, reviews: [{login: 'other', state: 'DISMISSED'}]}), [add]);
  assert.deepEqual(await status({...review, labels: ['Needs Review'], reviews: [asked, {login: 'other', state: 'COMMENTED'}]}), [remove]);
});

test('draft and closed pull requests never keep Needs Review', async () => {
  assert.deepEqual(await status({action: 'synchronize', draft: true, labels: ['Needs Review']}), [remove]);
  assert.deepEqual(await status({event: 'pull_request_review', action: 'submitted', state: 'closed', labels: ['Needs Review']}),
    [remove]);
});

test('a trusted completion updates a fork review while a direct review event selects nothing', async () => {
  const review = {event: 'pull_request_review', action: 'submitted', fork: true, labels: ['Needs Review']};
  assert.deepEqual(await status({...review, reviews: [approved]}), [remove]);
  // No caller sends direct review events any more; the legacy path that read
  // them is gone, fork or not.
  assert.deepEqual(await runAll([{...review, reviews: [approved]}], 'MEMBER', {eventName: 'pull_request_review'}), []);
  const trusted = {action: 'opened', labels: ['Needs Review'], reviews: [approved]};
  assert.deepEqual(await runAll([trusted], 'MEMBER', {eventName: 'pull_request_review', expectedOpen: []}), []);
  assert.deepEqual(await status({action: 'synchronize', fork: true, labels: ['Needs Review'], reviews: [approved]}), [remove]);
});

test('New contributor goes on a newcomer\'s first pull request', async () => {
  const pull = {action: 'opened', labels: ['Needs Review']};
  assert.deepEqual(await runAll([pull], 'FIRST_TIME_CONTRIBUTOR'), [{action: 'add', labels: ['New contributor']}]);
  assert.deepEqual(await runAll([pull], 'MEMBER'), []);
});

test('a fork run without a linked PR uses its exact repository, branch and commit', async () => {
  const fork = {number: 7, action: 'opened', fork: true, mergeable: false, labels: ['Needs Review']};
  const other = {number: 8, action: 'opened'};
  assert.deepEqual(await runAll([fork, other], 'MEMBER', {run: {pull_requests: []}, expectedOpen: [7]}),
    [{action: 'add', labels: ['Has Conflicts'], number: 7}]);
  for (const run of [
    {pull_requests: [], head_sha: 'older'}, {pull_requests: [], head_repository: null},
    {path: '.github/workflows/other.yml'}, {event: 'push'}, {repository: {id: 2, full_name: 'someone/test'}},
  ]) {
    assert.deepEqual(await runAll([fork, other], 'MEMBER', {run, expectedOpen: []}), []);
  }
});

test('reopening a clean PR removes its old conflict label and selects it for area labels', async () => {
  const pull = {number: 11, action: 'reopened', mergeable: true, labels: ['Needs Review', 'Has Conflicts']};
  assert.deepEqual(await runAll([pull], 'MEMBER', {expectedOpen: [11]}), [{action: 'remove', labels: ['Has Conflicts']}]);
  assert.deepEqual(await runAll([{...pull, state: 'closed', action: 'closed'}], 'MEMBER', {expectedOpen: []}),
    [remove, {action: 'remove', labels: ['Has Conflicts']}]);
});

test('no label run is ever cancelled by a concurrency group', () => {
  // GitHub cancels queued runs of a group even without cancel-in-progress,
  // and a cancelled run stays on the head commit as a failed check.
  for (const file of labellingWorkflows()) {
    assert.doesNotMatch(read(file), /^\s*concurrency:/m, file);
  }
  assert.doesNotMatch(fs.readFileSync(CONFLICT_SCAN, 'utf8'), /concurrency:/);
});

// The state of one pull request under the rule.
const state = (pull: Pull) => {
  const {pr, reviews} = pullRequest(pull);
  return reviewState(pr, reviews);
};

test('reviewState names every state a pull request can be in', () => {
  const changes = {login: 'other', state: 'CHANGES_REQUESTED'};
  assert.equal(state({action: '', state: 'closed', reviews: [changes]}), State.CLOSED);
  assert.equal(state({action: '', draft: true, reviews: [approved]}), State.DRAFT);
  assert.equal(state({action: '', reviews: [approved]}), State.APPROVED);
  assert.equal(state({action: '', reviews: [changes]}), State.WAITING_ON_AUTHOR);
  assert.equal(state({action: ''}), State.NEEDS_REVIEW);
  assert.deepEqual(Object.values(State).sort(), ['approved', 'closed', 'draft', 'needs_review', 'waiting_on_author']);
});

test('reviewState moves between review states as reviews and pushes come in', () => {
  const changes = {login: 'other', state: 'CHANGES_REQUESTED'};
  const pushed = {...changes, commit: 'older-sha'};

  // Opened, changes requested, pushed, approved.
  assert.equal(state({action: ''}), State.NEEDS_REVIEW);
  assert.equal(state({action: '', reviews: [changes]}), State.WAITING_ON_AUTHOR);
  assert.equal(state({action: '', reviews: [pushed]}), State.NEEDS_REVIEW);
  assert.equal(state({action: '', reviews: [pushed, approved]}), State.APPROVED);

  // An approval, then changes requested by another member, then a push.
  assert.equal(state({action: '', reviews: [approved, changes]}), State.WAITING_ON_AUTHOR);
  assert.equal(state({action: '', reviews: [approved, pushed]}), State.NEEDS_REVIEW);

  // A dismissed approval or change request no longer counts.
  assert.equal(state({action: '', reviews: [{login: 'reviewer', state: 'DISMISSED'}]}), State.NEEDS_REVIEW);
  assert.equal(state({action: '', reviews: [changes, {login: 'other', state: 'DISMISSED'}]}), State.NEEDS_REVIEW);

  // Closing and drafting win over any review.
  assert.equal(state({action: '', state: 'closed', reviews: [approved]}), State.CLOSED);
  assert.equal(state({action: '', draft: true, reviews: [changes]}), State.DRAFT);
});

test('the sweep leaves conflict labels to the conflict-labels job', async () => {
  // On schedule and dispatch the caller runs conflict-labels next to the
  // sweep, so the sweep does not write "Has Conflicts" a second time.
  for (const event of ['schedule', 'workflow_dispatch']) {
    const pulls = [
      {action: '', number: 21, mergeable: false, labels: []},
      {action: '', number: 22, mergeable: true, labels: ['Has Conflicts']},
    ];
    assert.deepEqual(
      await runAll(pulls, 'MEMBER', {eventName: event, expectedOpen: [21, 22]}),
      [{...add, number: 21}, {...add, number: 22}],
    );
  }
  // A trusted completion labels conflicts, as it is the only job on the PR.
  const completion = [{action: 'opened', number: 21, mergeable: false, labels: []}];
  assert.deepEqual(await runAll(completion, 'MEMBER', {expectedOpen: [21]}),
    [add, {action: 'add', labels: ['Has Conflicts']}]);
});

test('the sweep repairs open pull requests and missed closes', async () => {
  const sweep = (pulls: Pull[]) => runAll(pulls, 'MEMBER', {eventName: 'schedule', expectedOpen: [103, 104, 105, 106, 107]});
  const changes = {login: 'other', state: 'CHANGES_REQUESTED'};
  assert.deepEqual(await sweep([
    // Approved under an older rule, still labelled.
    {action: '', number: 103, labels: ['Needs Review'], reviews: [approved]},
    // Waiting on its author.
    {action: '', number: 104, labels: ['Needs Review'], reviews: [changes]},
    // Missing its label, from a fork.
    {action: '', number: 105, fork: true},
    // Already right.
    {action: '', number: 106, labels: ['Needs Review']},
    {action: '', number: 107, draft: true},
    // Closed while the event workflow was unavailable.
    {action: '', number: 108, state: 'closed', labels: ['Needs Review']},
  ]), [
    {...remove, number: 103},
    {...remove, number: 104},
    {...add, number: 105},
    {...remove, number: 108},
  ]);
});

test('the caller sweeps on schedule and workflow_dispatch', () => {
  const job = read(CALLER).match(/\n {2}pull-requests:\n((?: {4}.*\n| {6}.*\n)+)/);
  assert.ok(job, `${CALLER} has no job pull-requests`);
  assert.match(read(CALLER), /workflow_run:.*\n    workflows: \[Pull request scan\]\n    types: \[completed\]/);
  for (const event of ['pull_request', 'pull_request_review', 'schedule', 'workflow_dispatch']) assert.ok(job[1].includes(`"${event}"`));
  assert.match(job[1], /pull-requests: write/);
  assert.match(read(PULL_REQUESTS), /pr-number: \$\{\{ steps\.pulls\.outputs\.open \}\}/);
  assert.match(read(PULL_REQUESTS), /sync-labels: true/);
  // Reviews change no paths, so the area labels skip them in both forms.
  assert.match(read(PULL_REQUESTS), /github\.event_name != 'pull_request_review'/);
  assert.match(read(PULL_REQUESTS), /github\.event\.workflow_run\.event != 'pull_request_review'/);
});

test('one temporarily unavailable pull request leaves the rest of the sweep running', async () => {
  const pulls = [{action: '', number: 10}, {action: '', number: 11}];
  assert.deepEqual(await runAll(pulls, 'MEMBER', {eventName: 'workflow_dispatch', unavailable: 10, expectedOpen: [11]}),
    [{...add, number: 11}]);
});

test('the label jobs load their scripts from AnkiQuest/Infra, never pull request code', () => {
  const text = read(PULL_REQUESTS);
  const checkouts = [...text.matchAll(/uses: actions\/checkout@\S+.*\n {8}with:\n((?: {10}.*\n)+)/g)];
  assert.equal(checkouts.length, 1);
  assert.match(checkouts[0][1], /repository: AnkiQuest\/Infra\n/);
  assert.match(checkouts[0][1], /ref: master\n/);
  assert.match(checkouts[0][1], /path: ankiquest-dev\n/);
  assert.match(checkouts[0][1], /persist-credentials: false\n/);
  assert.match(checkouts[0][1], /sparse-checkout: \.github\/scripts\/\n/);
  assert.doesNotMatch(text, /uses: actions\/(?:download-artifact|cache)@/);
  assert.match(jobScript(PULL_REQUESTS, 'reconcile'), /require\('\.\/ankiquest-dev\/\.github\/scripts\/pr-label-events\.ts'\)/);
});

// A fake GitHub API for one pull request whose label calls fail as `fail`
// says, and the calls and warnings a sync makes against it.
function flaky(labels: string[], fail: (call: number) => Error | null) {
  const pr = {...pullRequest({action: '', labels}).pr};
  const calls: string[] = [];
  const warnings: string[] = [];
  const attempt = (action: string, apply: () => void) => {
    calls.push(action);
    const error = fail(calls.length);
    if (error) {
      throw error;
    }
    apply();
  };
  const github = {
    rest: {
      issues: {
        addLabels: async (args: {labels: string[]}) =>
          attempt('add', () => pr.labels.push(...args.labels.map(name => ({name})))),
        removeLabel: async (args: {name: string}) =>
          attempt('remove', () => { pr.labels = pr.labels.filter(label => label.name !== args.name); }),
      },
      pulls: {get: async () => ({data: structuredClone(pr)}), listReviews: async () => ({data: []})},
    },
    paginate: async (method: () => Promise<{data: unknown[]}>) => (await method()).data,
  };
  const core = {info: () => {}, warning: (text: string) => warnings.push(text)};
  const sync = () => syncLabels({github, core, ...REPO, pr: structuredClone(pr)});
  return {pr, calls, warnings, sync};
}

test('a 5xx that outlasts the retries is a warning, and the next pass retries it', async () => {
  // The first add fails, the second pass reads the pull request again and
  // adds the label.
  const once = flaky([], call => (call === 1 ? httpError(500) : null));
  assert.equal(await once.sync(), State.NEEDS_REVIEW);
  assert.deepEqual(once.calls, ['add', 'add']);
  assert.deepEqual(once.pr.labels, [{name: 'Needs Review'}]);

  // A failure on every pass leaves the job green, with a warning.
  const always = flaky([], () => httpError(502));
  assert.equal(await always.sync(), State.NEEDS_REVIEW);
  assert.equal(always.calls.length, MAX_PASSES);
  assert.ok(always.warnings.some(text => /not settled/.test(text)));
});

test('a label already removed or added is no failure', async () => {
  // Another run removed it between the read and the call.
  const gone = flaky(['Needs Review'], () => {
    gone.pr.labels = [];
    return httpError(404);
  });
  gone.pr.draft = true;
  assert.equal(await gone.sync(), State.DRAFT);
  assert.deepEqual(gone.calls, ['remove']);
  assert.deepEqual(gone.warnings, []);

  const there = await addLabel({
    github: {rest: {issues: {addLabels: async () => { throw httpError(422); }}}},
    core: {info: () => {}}, ...REPO, issue_number: 1, labels: [], name: 'Needs Review',
  });
  assert.equal(there, Outcome.STALE);
});

test('other errors still fail the job', async () => {
  const denied = flaky([], () => httpError(403, 'Resource not accessible by integration'));
  await assert.rejects(denied.sync(), /not accessible/);
});

test('a secondary rate limit is waited out', {timeout: 5000}, async (t) => {
  t.mock.timers.enable({apis: ['setTimeout']});
  let tries = 0;
  const github = {rest: {issues: {removeLabel: async () => {
    tries++;
    if (tries === 1) {
      throw Object.assign(httpError(403, 'You have exceeded a secondary rate limit'), {response: {headers: {'retry-after': '1'}}});
    }
  }}}};
  const pending = removeLabel({github, core: {info: () => {}}, ...REPO, issue_number: 1, labels: [{name: 'x'}], name: 'x'});
  await new Promise(resolve => setImmediate(resolve));
  t.mock.timers.tick(1000);
  assert.equal(await pending, Outcome.CHANGED);
  assert.equal(tries, 2);
});

test('an overlapping run that read an older state corrects itself', async () => {
  // This run read the pull request before it was approved; by the time it
  // labels, it is approved. Its second pass reads the approval and removes
  // the label it added.
  const {pr} = pullRequest({action: ''});
  let reads = 0;
  const calls: string[] = [];
  const github = {
    rest: {
      issues: {
        addLabels: async (args: {labels: string[]}) => { calls.push('add'); pr.labels.push(...args.labels.map(name => ({name}))); },
        removeLabel: async (args: {name: string}) => { calls.push('remove'); pr.labels = pr.labels.filter(label => label.name !== args.name); },
      },
      pulls: {get: async () => ({data: structuredClone(pr)}), listReviews: async () => ({data: reads++ === 0 ? [] : pullRequest({action: '', reviews: [approved]}).reviews})},
    },
    paginate: async (method: () => Promise<{data: unknown[]}>) => (await method()).data,
  };
  const result = await syncLabels({github, core: {info: () => {}, warning: () => {}}, ...REPO, pr: structuredClone(pr)});
  assert.equal(result, State.APPROVED);
  assert.deepEqual(calls, ['add', 'remove']);
  assert.deepEqual(pr.labels, []);
});

test('the label jobs make their label calls through labels.ts', () => {
  // Direct calls would fail the job on a 5xx or a label already changed.
  const texts = [...labellingWorkflows().map(read), fs.readFileSync(CONFLICT_SCAN, 'utf8'), fs.readFileSync(RULE, 'utf8')];
  for (const text of texts) {
    assert.doesNotMatch(text, /rest\.issues\.(addLabels|removeLabel)\(/);
  }
  assert.match(fs.readFileSync(CONFLICT_SCAN, 'utf8'), /LABELS_SCRIPT: \$\{\{ github\.action_path \}\}\/\.\.\/\.\.\/scripts\/labels\.ts/);
});
>>>>>>> origin/master
