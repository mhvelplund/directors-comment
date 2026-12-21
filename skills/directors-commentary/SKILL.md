---
name: directors-commentary
description: Use when writing, changing, refactoring or reviewing code in a repo that uses Director's Comments (`<dc ...>` anchors, `.dc.yaml` sidecars), or when asked to capture why code is the way it is. Reads the recorded decisions before editing, never silently breaks them, and records your own non-obvious decisions and reasoning in sidecars so a human can follow your thought process. Builds on the `directors-comments` skill for syntax, sidecars and installing `dc`.
---

# Director's commentary

Work so the reasoning behind the code survives you. The code carries terse comments; the long explanation lives in
director's comments, read on demand with `dc`. Syntax, sidecar layouts, installing `dc` and missing delegates are in the
`directors-comments` skill: follow it for anything mechanical.

## 1. Before you edit: respect recorded decisions

For every place you will change, and the code you will call or move, run `dc show <file>:<line>`. Read `summary`; read
`comment` when you are about to change that behavior. A comment is a constraint, not a suggestion.

If your task would break a stated reason (a limit, an ordering, a "do not", a premise that changing the code makes
false), **stop and ask before editing**. Say which comment (`id`, file, its summary), what in the task conflicts, and
offer the choices:

1. Keep the design and adjust the task.
2. Change it on purpose: you edit the code and rewrite the comment so it is true again.

Never override silently, and never silently drop the user's request. If the user already chose option 2 explicitly,
go ahead and say in the summary that you overrode the decision. If `dc` or a delegate is missing, say plainly that you
could not read the recorded decisions.

## 2. While you edit: record what is not obvious

Write a director's comment only for a decision that passes this test: a reviewer would ask "why not X?", or a later edit
could plausibly break it. That covers a real alternative you rejected, a constraint or trade-off, a workaround, an
ordering that matters, and code that looks wrong but is right. Skip anything the code already says.

- Anchor the smallest span the decision governs (a point anchor for a single line). One decision, one id.
- The inline code comment stays terse: at most one line, saying what or pointing at the anchor. It never carries the
  reasoning. A multi-line `//` explanation belongs in the sidecar.
- Write the entry for a human who was not there. State facts as facts and your assumptions as assumptions. Never invent
  measurements, requirements or sources.
- Rewrite entries for code you changed so they stay true. No author, dates or "changed to X" notes; git has history.

Entry shape (the first paragraph is the summary and must stand alone; omit parts that are empty):

```yaml
retry-delay: |
  Quadratic backoff between upstream retries.

  **Why:** the last of three attempts must still land inside the 2 s client timeout.

  **Alternatives:** exponential backoff overshoots that timeout on attempt 3.

  **Do not change if / revisit when:** the client timeout changes, or attempts go above three.

  **Thought process:** (optional) how you got here, dead ends, what you checked and what you assumed.
```

Template and two worked entries: `references/entry-template.md`. Flows: `references/examples.md`.

## 3. After you edit: verify and report

- Update the comments of code you changed; move sidecar entries with moved code.
- Run `dc lint <path>`. Fix errors. A warning for an anchor without a comment is a forgotten entry.
- End with a short summary: decisions recorded (ids), decisions you overrode with the user's consent, and anything you
  could not check.

## Do not

| Mistake                                                       | Instead                                                  |
|---------------------------------------------------------------|----------------------------------------------------------|
| Anchor and explain every function                             | Only decisions that pass the test in section 2           |
| Write an essay in a `//` comment                              | One line in code, the reasoning in the sidecar           |
| Leave the reasoning only in the chat reply                    | Put it in the sidecar; the chat is gone tomorrow         |
| Edit code under a comment that forbids it, then fix the text  | Ask first (section 1)                                    |
| Open a sidecar file to read comments                          | `dc show`; it returns only what applies                  |
| Record a guess as a fact                                      | Mark it as an assumption, or leave it out                |
