# Using this with other agents

Install the skill with [`npx skills`](https://github.com/vercel-labs/skills), which puts it into the agents it finds:

```sh
npx skills add mhvelplund/directors-comment --skill directors-comments --skill directors-commentary  # asks which agents
npx skills add mhvelplund/directors-comment --skill directors-comments --skill directors-commentary -g -y  # global
```

`directors-commentary` is the companion: it makes the agent record its reasoning in director's comments and respect the
decisions already there. It relies on `directors-comments` for the mechanics, so install both.

The skill is a Claude Code skill directory, and Claude Code loads `SKILL.md` when its description matches the task.

Nothing in it is specific to Claude Code. `dc` is a plain command line tool and the instructions are markdown, so for
other agents put the body of `SKILL.md` (everything below the front matter) where that agent reads standing
instructions:

| Agent                | Where                                                    |
|----------------------|----------------------------------------------------------|
| Agents reading `AGENTS.md` | a "Director's Comments" section in `AGENTS.md`     |
| Gemini CLI           | `GEMINI.md`                                              |
| Cursor               | a rule in `.cursor/rules/`, set to apply to all files    |
| GitHub Copilot       | `.github/copilot-instructions.md`                        |

Keep `references/examples.md` next to it and link to it, or paste it in if the agent cannot follow links. The agent
needs shell access to run `dc`; without it, the skill has nothing to read comments with.

Only the Claude Code format is intended to be tested; `docs/skill-scenarios/` has the scripted scenarios, and no agent run has been recorded yet.
