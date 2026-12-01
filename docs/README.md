# The documents

The house standard for this tree. Each one says one thing, and says it where
somebody will look for it.

| Document | What it is |
|---|---|
| [`../AGENTS.md`](../AGENTS.md) | the entry point for an agent working in this repository |
| [`../KNOWN-GAPS.md`](../KNOWN-GAPS.md) | what this tree does not do, and what its gates cannot see |
| [`../CONTRIBUTING.md`](../CONTRIBUTING.md) | how to contribute: one topic per commit, and what must be green |
| [`architecture.md`](architecture.md) | the layers, the seams, the doors and the front ends |
| [`agent-playbook.md`](agent-playbook.md) | how to drive craftkit from a tool, and how to read the results |
| [`clean-room.md`](clean-room.md) | the independent rule, and the table of products |
| [`dependency-policy.md`](dependency-policy.md) | the licence, ban and source policy |
| [`recipes/add-a-command.md`](recipes/add-a-command.md) | add a command to a battery |
| [`recipes/add-a-battery.md`](recipes/add-a-battery.md) | add a battery (a new plugin) |
| [`recipes/add-a-crate.md`](recipes/add-a-crate.md) | add a crate, and give it a layer |
| [`recipes/change-a-command.md`](recipes/change-a-command.md) | change a command's parameters — a format and a prose change |
| [`recipes/fix-a-crash.md`](recipes/fix-a-crash.md) | the regression-test discipline for a crash |
| [`survey-a2ui.md`](survey-a2ui.md) | a reading of a2ui's patterns against this tree, and what a downstream application would need this tree to grow |
| [`survey-a2ui-review.md`](survey-a2ui-review.md) | the record of the adversarial review of that survey: every round, every finding and every fix |
| [`survey-ag-ui.md`](survey-ag-ui.md) | a reading of the agent-UI protocol's patterns against this tree's doors, and the twenty-one patterns judged one by one |
| [`survey-ag-ui-review.md`](survey-ag-ui-review.md) | the record of the adversarial review of that survey: four attackers, two rounds, twenty-one corrections, and the findings that were thrown out |
| [`survey-batteries.md`](survey-batteries.md) | the survey of the batteries: what of each family tree is still not here |
| [`survey-lsp.md`](survey-lsp.md) | the measurement of the language server's use, and when it is worth asking it |
| [`survey-gap.md`](survey-gap.md) | the survey of what this tree still lacks, and what it would cost to close |
| [`door-parity.md`](door-parity.md) | the doors side by side: what each one is, and what each one is not |
| [`a2ui-compat-layer.md`](a2ui-compat-layer.md) | the design and the arcs for an a2ui-compatible surface: what it adds, what it changes, and how it is built |
| [`plans/README.md`](plans/README.md) | the plans: one per project in the family tree, the arcs each names, and the order across them |
| [`../skills/craftkit-editing/SKILL.md`](../skills/craftkit-editing/SKILL.md) | the checklist for changing something |
| [`../skills/craftkit-checking/SKILL.md`](../skills/craftkit-checking/SKILL.md) | the checklist for something that is broken |

The **README** at the root is the design: what the tree is, what it does, and
how it got there. It is long, and it is a build log — the sections are numbered
and they were written in order. `KNOWN-GAPS.md` §6 lists the places where the
README has been overtaken by the code.

There are two gates, and they are not the same thing:

- `crates/craftkit-gates` is **this tree's own gate** — the deny attribute, the
  layering, "a plugin is a plugin", the front end is thin, and the bounds in
  the prose. Run it with `cargo test -p craftkit-gates`.
- `xtask/` is the **outer gate** — `cargo xtask doctor`, `cargo xtask ci`, and
  the phases `ci` runs. `KNOWN-GAPS.md` §1 says what is true of it in this
  tree today.
