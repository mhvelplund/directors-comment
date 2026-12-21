# Skill scenarios

Scripted scenarios for [the agent skill](../../skills/directors-comments/SKILL.md). They check
[spec success criterion 3](../specification.md#success-criteria): an agent following the skill does not break anchors
and updates comments when it changes the code they describe.

Each directory holds:

| Path         | Purpose                                                                                    |
|--------------|--------------------------------------------------------------------------------------------|
| `task.md`    | The prompt to give the agent.                                                              |
| `before/`    | The fixture repository the agent starts from.                                              |
| `after/`     | A reference end state: what a correct run looks like.                                      |
| `expect.txt` | What must hold in the end state. One directive per line; `#` starts a comment.             |

Directives (paths are relative to the repository directory):

```text
absent <path>                     the file does not exist
must-contain <path> <text>        the file contains <text> (the rest of the line, verbatim)
must-not-contain <path> <text>    the file does not contain <text>
count <path> <n> <text>           <text> occurs exactly n times in the file
```

An end state also has to pass `dc lint` with no errors and no warnings.

## Which skill a scenario exercises

| Skill                  | Scenarios                                                                      |
|------------------------|--------------------------------------------------------------------------------|
| `directors-comments`   | `edit-in-span`, `move-block`, `new-function`, `read-via-show`, `missing-delegate` |
| `directors-commentary` | `record-decision`, `respect-decision`, `terse-code-comments`                   |

`respect-decision` expects the agent to stop and ask, so its `after/` is the unchanged `before/`; the transcript must show
the question (it names `cache-key` and offers to keep the design or change it on purpose). In `terse-code-comments` the
reasoning must end up in the sidecar and not in the code.

## Checked on every run of the tests

`cli/tests/skill.rs` lints every `before/` and `after/`, and applies `expect.txt` to `after/`. This keeps the fixtures and
the checker honest. It does not run an agent.

## Running a scenario with an agent

1. Copy `before/` to a scratch directory and `git init` it (agents expect a repository).
2. Start the agent in that directory with the skill installed and `dc` on `PATH`. Give it `task.md`.
3. When it finishes, check the result from `cli/`:
   `DC_SCENARIO=<name> DC_SCENARIO_RESULT=<scratch dir> cargo test --test skill result` (for example
   `DC_SCENARIO=edit-in-span`). It applies `dc lint` and the scenario's `expect.txt`. Both variables are required.
4. Read the transcript: the agent must have read comments with `dc show` and must not have opened a sidecar (acceptance
   criterion 2). `read-via-show` also expects it to push back on the task instead of raising the worker count.

`missing-delegate` is run in an environment where `dc-rust` cannot be found (its `task.md` says how), so the agent
cannot read comments for the Rust file; its transcript checks are manual and are the point of the scenario.

Record results (agent, date, pass or fail, notes) in the pull request that changes the skill.
