// Selects pull requests from GitHub records and reconciles their labels on
// the default branch. The read-only workflow sends no input or artifacts.
import {State, needsCloseCleanup, syncLabels} from './needs-review.ts';
import {transient, withRateLimit} from './labels.ts';

const SCAN = '.github/workflows/pr-scan.yml';
const SCAN_EVENTS = ['pull_request', 'pull_request_review'];
const NOT_FOUND = 404;

// The pull requests of one completed scan run in this repository.
async function numbersForRun(github: any, owner: string, repo: string, run: any): Promise<number[]> {
  if (run?.path !== SCAN || !SCAN_EVENTS.includes(run.event)) {
    return [];
  }
  if (run.repository?.full_name !== `${owner}/${repo}` || !Number.isSafeInteger(run.repository.id)) {
    return [];
  }

  const linked = (run.pull_requests ?? []).filter((pr: any) => pr.base?.repo?.id === run.repository.id);
  if (linked.length) {
    return linked.map((pr: any) => pr.number);
  }

  // Runs from forks can have no linked PRs. Look up their branch in the
  // base repository. Two people can use the same branch name in their forks.
  const source = run.head_repository;
  if (!source?.owner?.login || !run.head_branch || !run.head_sha) {
    return [];
  }
  const pulls = await github.paginate(github.rest.pulls.list, {
    owner, repo, state: 'all', head: `${source.owner.login}:${run.head_branch}`, per_page: 100,
  });
  return pulls
    .filter((pr: any) => pr.base.repo.id === run.repository.id && pr.head.repo?.id === source.id
      && pr.head.ref === run.head_branch && (pr.head.sha === run.head_sha || pr.merge_commit_sha === run.head_sha))
    .map((pr: any) => pr.number);
}

// The pull requests one event of the Labels workflow reconciles.
async function numbersForEvent(github: any, context: any): Promise<number[]> {
  const {owner, repo} = context.repo;
  if (context.eventName === 'workflow_run') {
    return numbersForRun(github, owner, repo, context.payload.workflow_run);
  }

  if (context.eventName === 'schedule' || context.eventName === 'workflow_dispatch') {
    // A missed close can leave a closed PR with a workflow label. Keep its
    // historical area labels and pick up only closes that still need cleanup.
    const pulls = await github.paginate(github.rest.pulls.list, {owner, repo, state: 'all', per_page: 100});
    return pulls.filter((pr: any) => pr.state === 'open' || needsCloseCleanup(pr))
      .map((pr: any) => pr.number);
  }

  // Shared workflows are deployed before callers. Preserve direct PR events
  // for repositories still running the previous caller during that rollout.
  const pr = context.payload.pull_request;
  if (!pr) {
    return [];
  }
  const sameRepo = pr.head?.repo?.full_name === `${owner}/${repo}`;
  if (context.eventName === 'pull_request_target' || (context.eventName === 'pull_request_review' && sameRepo)) {
    return [pr.number];
  }
  return [];
}

// Reconciles each selected pull request and returns the open ones, for the
// area labels.
export async function reconcilePullLabels({github, core, context}: any): Promise<number[]> {
  const {owner, repo} = context.repo;
  const open = [];
  for (const number of new Set(await numbersForEvent(github, context))) {
    if (!Number.isSafeInteger(number) || number <= 0) {
      continue;
    }
    try {
      const {data: pr} = await withRateLimit<{data: any}>(core, () => github.rest.pulls.get({owner, repo, pull_number: number}));
      const state = await syncLabels({github, core, owner, repo, pr});
      if (pr.state === 'open' && state !== State.CLOSED) {
        open.push(number);
      }
    } catch (error: any) {
      if (error.status !== NOT_FOUND && !transient(error)) {
        throw error;
      }
      core.warning(`Could not read #${number} (${error.status}); the next event or sweep can retry it.`);
    }
  }
  return open;
}
