# M4: Basic agent skill

**Status: done**, with one open item: [the install step](#how-the-skill-gets-dc).

## Goal

Ship a skill that teaches AI agents to read, preserve and maintain director's comments, with `dc show` as the way to
read them.

## Why this order

The skill depends on a stable CLI (M1), and on being able to install `dc` without building it (M3). Writing it earlier
would mean guessing at the output.

## Scope

The skill must make clear that agents should (from [Agent skill](../specification.md#agent-skill)):

- Use `dc show <file>:<line>` to read only the comments relevant to the code they are working on, and not whole sidecars.
- Never remove, move or break anchors when editing code, and keep spans balanced. Run `dc lint` after edits.
- Record their own reasoning and context for code in its director's comment, instead of long inline comments.
- **Update the affected director's comments when they change code**, since drift is not detected automatically.

Also included:

- How the skill obtains `dc`: check PATH, otherwise use the install script from M3. Skip with a clear message if the
  platform is unsupported.
- A short reference of the anchor syntax and the sidecar layout, sized to keep the skill small (the agent should not need
  the full spec).
- Two or three worked examples, such as a refactor that moves an anchored block, and a new function that gets a new
  anchor and comment.
- Packaging in the form agents can consume (a Claude Code skill directory, with a note on adapting it for other
  agents). Which formats to support first is decided here.

## Out of scope

- An MCP server (M5).
- Migrating existing comments (M5).
- Automated drift detection (M5). The skill relies on instruction to keep comments in sync.
- Teaching agents about editors or the extension.

## Spec sections covered

- [Agent skill](../specification.md#agent-skill)
- [Success criteria](../specification.md#success-criteria), item 3.

## Deliverables

- The skill directory, with `SKILL.md` and reference files.
- A set of scripted scenarios (a fixture repo plus a task, and the expected end state) used to check the skill.

## Acceptance criteria

1. Spec success criterion 3: in the scripted scenarios, an agent following the skill leaves `dc lint` clean, and updates
   the comments of code it changed.
2. In the scenarios, the agent reads comments with `dc show` and does not open sidecar files directly.
3. The skill's size is recorded, since its own context cost counts against the goal of the project.

## Dependencies and risks

- Depends on M1 and M3.
- **Agents ignoring the instruction to update comments.** Mitigation: scenarios that test this explicitly, and wording
  iteration based on the results. A `dc lint` check in CI is the backstop.
- **Skill size.** A long skill defeats the point. Mitigation: keep it short and measure it.

## Outcome

- **Skill:** [`skills/directors-comments/`](../../skills/directors-comments): `SKILL.md`, plus
  `references/examples.md` (three worked examples) and `references/other-agents.md`.
- **Size:** `SKILL.md` is 5,101 bytes (about 1.3k tokens); it is the only file loaded up front, and `cli/tests/skill.rs`
  fails if it grows past 6,000 bytes. The reference files add 3,884 bytes and are read on demand.
- **Formats:** Claude Code skill directory first. Other agents get the same text as standing instructions, as described in
  `references/other-agents.md`.
- **Scenarios:** [`docs/skill-scenarios/`](../skill-scenarios): `move-block`, `new-function`, `edit-in-span` and
  `read-via-show`. The tests lint every starting point and reference end state and check the end states against each
  `expect.txt`. They do not run an agent; the README there says how to run one and check its result.

### Companion skill: `directors-commentary`

After M4, a second skill, `skills/directors-commentary/`, adds the working style: respect recorded decisions (stop and
ask on a conflict), record non-obvious decisions with their reasoning and alternatives, keep code comments to a line.
`directors-comments` stays the reference for syntax, sidecars and installing `dc`. The scenarios `record-decision`,
`respect-decision` and `terse-code-comments` exercise it, and `cli/tests/skill.rs` applies the same size budget to both
`SKILL.md` files. Like the first skill, it has not been run against an agent yet.

### How the skill gets `dc`

M3 has not landed, so there is no install script yet. The skill checks `PATH`, then points to the GitHub releases (and
`cargo install --git` for people with Rust), and says to carry on without comments on unsupported platforms. When M3
ships its install script, replace step 2 of "Getting `dc`" in `SKILL.md` with that one-liner.

### Acceptance criteria

1. **Not yet run against an agent.** The scenarios and the checker exist and are tested; recording an agent's runs is a
   manual step (see the scenarios README) and should be added to the pull request that changes the skill.
2. Same: the `dc show` rule is checked on the transcript, by hand.
3. Done: size recorded above and enforced by a test.
