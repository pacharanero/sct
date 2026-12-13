# Nightly pull request triage

Be concise and avoid unnecessary notifications and comments. Follow the repository's agent instructions and use the current default branch as the basis for triage.

## 1. Dependabot

Merge straightforward Dependabot patch or minor updates only when CI is green and the changes are unproblematic. Leave breaking, uncertain, or failing updates for human review.

## 2. Other people's pull requests

Review pull requests opened by others, excluding Dependabot and your own, only when a genuinely new finding can help. Skip drafts, unchanged heads on which you already left findings or requested changes, and pull requests that are only conflicting because the base advanced.

Maintain exactly one automated issue comment per engaged pull request. List comments using `gh api repos/<owner>/<repo>/issues/<number>/comments` and match the raw body against `<!-- claude-nightly-review -->`; the marker is invisible in rendered views. If multiple marked comments exist, retain the oldest and delete the others. If the surviving note already records the current head SHA, do not edit it. Otherwise replace its body with current findings, or create one only when there is a genuinely new finding. Start it with the marker followed by `Automated nightly note for @<me> — not a merge decision. Reviewed <short-sha> on <date>.` Inspect files at the actual PR head. Never submit a formal review or change unmarked human comments.

## 3. Your own pull requests

Never merge your own PR. Leave it for the maintainer. At most one Claude-authored PR may be awaiting review; if one exists, do not open another, but continue useful PR reviews.

## 4. Fallback work

Before choosing fallback work, verify the remote default branch as directed in [AGENTS.md](../AGENTS.md#assurance) and include the short commit SHA in the run report. If the branch or queue cannot be verified, report why and stop fallback triage. An unreadable queue is not an empty one.

If there is a mergeable simple Dependabot PR or an unmerged Claude PR awaiting review, defer fallback work. Otherwise, read [the autonomous queue](roadmap.md#autonomous-nightly-agent-queue) and check the [monthly audit](#5-monthly-house-style-audit). Take one assignment, in order:

1. The monthly audit if due and the standards are available.
2. The first unstarted queue item. Inspect existing coverage, then add a regression check against the stated contract. Follow [AGENTS.md](../AGENTS.md#assurance) for fixture and known-concept checks. Record evidence and any skipped checks, and remove the entry when shipping it. Do not decide clinical risk acceptance or regulatory applicability.

Open at most one PR for review. Other roadmap items, including audit findings and [maintainer decisions](queries.md), are not assignments. Put any new authorised bug investigations in the queue; the [previous audit](https://github.com/pacharanero/sct/blob/b012087d99c2832e67c2810f58a5db79ee833fbd/spec/roadmap.md#bug-audit---2026-08-28-ongoing) is closed.

If neither assignment is eligible, look through the roadmap, open issues and existing coverage for small tasks you could complete in one session. Suggest up to two in the run report without waiting for the maintainer to preselect them. For each, link to the relevant roadmap item, issue or spec, name the gap and the smallest useful change, and state how you would verify it. Skip work already covered, in progress or awaiting a human decision. Do not repeat earlier suggestions you can see unless there is new evidence. If nothing fits, say so briefly.

Suggestions belong in the run report only. Do not implement them, add them to the queue, or open issues or PRs for them without maintainer approval. This does not change PR triage or its permissions.

## 5. Monthly house-style audit

On eligible nights, compare today's UTC date with `Audit date: YYYY-MM-DD` in the [roadmap audit section](roadmap.md#house-style-audit) on the verified default branch. The audit is due after 30 days. If the date is missing, ambiguous, invalid or in the future, report that instead of guessing. Check for an existing audit PR before starting.

Use `audit-house-style` if installed, or follow the [house-style index](https://github.com/pacharanero/house-style/blob/main/AGENTS.md) and relevant standards at one recorded revision. Check repository evidence, including CI, security, clinical safety, releases, scripts and docs. Report inaccessible settings as unverified. If the standards cannot be read, defer the audit without advancing the date and continue with the queue.

The audit PR may change only the roadmap audit section. Recheck existing findings, remove verified resolutions, preserve open `HS-` IDs and use the next unused number from history for new gaps. Give each a priority, path or setting, applicable standard and test for completion. Summarise decisions needed in the run report. Do not implement fixes, change settings or assign findings to the queue.

After a completed audit, replace the date and standards revision even if no new gaps were found. Check links and `git diff --check`, follow the normal commit checks and report the result. Only a merged update starts the next interval; never open a duplicate while review is pending.
