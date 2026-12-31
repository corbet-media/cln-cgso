# cgso

**Structured outline plans (`outline.plan`).** Produces deterministic `outline.json` and `outline.md` with per-part purpose and length marks, either through `cai` (`text-generation`) or directly from `written` outlines supplied by the caller, following `cdso`, `cdsb`, and `cdst` descriptions and optionally contracting out `story.arc` parts.

## What `cgso` makes

| Kind | Role |
|---|---|
| `outline.plan` | Ordered plan of parts with structural roles, delivery modes, budgets (`size`, `part-size`, `share`), nesting `level`s, `transition`s, `presence` rules, and `part` marks |

Every run writes a structured JSON plan (`role: "outline"`, `application/json`) and a Markdown outline (`role: "outline"`, `text/markdown`), plus `part` and `part:<id>` marks for downstream compositions.

## What `cgso` does not make (and where its border is)

- **Stories (what happens, characters, conflict, turning points)**: `cgss` (`story.arc`). `cgso` contracts out `story.arc` through `make.parts` when a story is named.
- **Finished prose, titles, scripts, or humour**: `cgst` (`text.passage`, `text.short`, `text.script`) and `cgsh`.
- **Decks, blogs, reports, print PDFs, web pages, demos, keynotes, longform films**: `cgsd`, `cgsb`, `cgsr`, `cgsp`, `cgsw`, `cgsu`, `cgsk`, `cgsl` (which contract `outline.plan` from `cgso` and read its `part` marks).
- **User journeys across touchpoints**: `cgsj` (`journey.funnel`).

## Layout

| Path | Holds |
|---|---|
| [skill/README.md](skill/README.md) | How to look at `works/` first, choose `written` vs `cai`, and write an `outline.plan` brief |
| [skill/mistakes.md](skill/mistakes.md) | Typical outline defects (critic only, never maker) |
| [uses.toml](uses.toml) | Every `cdso`, `cdsb`, and `cdst` field followed by `cgso` and how |
| [orders/](orders/) | Ordinary `outline.plan` orders verified by `cgs conform --generator` |
| [schema/](schema/) | JSON Schema (2020-12) for `outline.plan` briefs |
| [src/](src/) | Generator library, CLI, `cdso` resolver, prompt builder, outline parser/formatter, and code checks |
| [works/README.md](works/README.md) | Stored works (empty in source; populated when orders run) |

## Sources

Checks and notes here cite work of others by a short path. The repositories:

| Cited as | By | Licence | Address |
|---|---|---|---|
| `one-shot` | Imaginative Prompting | MIT | https://github.com/Imaginative-Prompting/one-shot |
| `most-satisfying-animation` (`msa-*`) | Imaginative Prompting | code MIT, texts CC BY 4.0 | https://github.com/Imaginative-Prompting/most-satisfying-animation |
| `fleet` | Imaginative Prompting | MIT | https://github.com/Imaginative-Prompting/fleet |
| `wegoplace` | NeedWright LLC | MIT | https://github.com/Imaginative-Prompting/wegoplace |
