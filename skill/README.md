---
name: cgso
description: Plan structured outlines (outline.plan) from cdso descriptions, optional story.arc parts, and either cai text-generation or caller-written outlines.
---

# cgso: outlines

1. **Look at `works/` first.** Run `cgso list --store .` and `cgso find --store . <words>` to inspect similar outlines and `works/<name>/notes.md`. When derived `cdso` fields disagree with the person's verbatim `words`, the person's words win.
2. **Two ways to make `outline.plan`**:
   - **Written by whoever runs it** (`brief.written`): write the outline directly in `brief.written` (structured JSON object or Markdown/JSON string). No model is asked; all checks (`o.format`, `o.marks`, `o.unit`, `o.size`, `o.part_size`, `o.share`, `o.level`, `o.structure`) still run.
   - **Model-made via `cai`** (`text-generation`): omit `written`, state `zone` (`public`, `private`, or `confidential`), and pass `--cai <exchange>` (plus `tier`, `model`, `approval` when spending).
   - **Story parts**: when a story is named, set `brief.story` (contracts `story.arc` through `make.parts`) or pass a `story` input creation.

## When to use `cgso` vs a neighbour

| Need | Generator | Does not belong in `cgso` |
|---|---|---|
| `outline.plan` | `cgso` | Ordered work structure: roles, modes, budgets, levels, handoffs, and `part` marks |
| Story beats, conflict, turning points | `cgss` (`story.arc`) | Plot invention, characters, and dramatic arcs |
| Finished prose, titles, scripts | `cgst` (`text.*`) / `cgsh` | Writing full paragraphs, headlines, or dialogue |
| Slides, blogs, reports, PDFs, keynotes | `cgsd` / `cgsb` / `cgsr` / `cgsp` / `cgsk` | Visual layout or rendering (they contract `outline.plan` and read its `part` marks) |
| Cross-channel user funnel | `cgsj` (`journey.funnel`) | Multi-touchpoint conversion paths |

## Brief rules

- Schema lives in `schema/outline.plan.brief.json` (`cgso schema outline.plan`).
- Every brief states `topic` and `rights` (`holder`, SPDX `license`, `territories`, `audience`) — never assume rights.
- Pass `cdso` descriptions via `entries` (`{"outline": "..."}`). Without an entry, `cgso` uses `cgso-neutral` (`aim = "explain"`, `progression = "answer-first"`, `flow = "linear"`, `unit = "words"`).
- `cdso` controls `character`, `signature`, `never`, `aim`, `progression`, `flow`, `unit`, `size`, and ordered `[[part]]` slots (`role`, `mode`, `part-size`, `share`, `level`, `transition`, `presence`). Unfollowed categories or invalid values are reported in `notFollowed`, never dropped silently.
- Omit `transition` on the final part, at the end of a `branching` drill-down, and on every part in `random-access` outlines. Keep `level = 2+` linear sub-parts within their parent's `size`, and keep `branching` `level = 2+` drill-downs off-spine (`share = 0`).
- Set `"rough": true` for a quick skeleton with complete `part` and `part:<id>` marks (`rough` never spends money and contracts `story.arc` as rough).

## Examples (`brief` payloads)

### `outline.plan` (caller-written)

```json
{
  "topic": "How incremental caching cut CI time in half",
  "title": "Faster CI with shared caches",
  "audience": "Platform engineers",
  "unit": "words",
  "size": [400, 600],
  "written": {
    "title": "Faster CI with shared caches",
    "summary": "Problem-solution engineering note grounded in benchmark timings.",
    "aim": "explain",
    "progression": "problem-solution",
    "flow": "linear",
    "unit": "words",
    "parts": [
      { "id": "hook", "about": "Show the 19-second cold build stall.", "role": "hook", "mode": "text", "level": 1, "size": 90, "transition": "contrast" },
      { "id": "solution", "about": "Explain content-addressed cache keys.", "role": "solution", "mode": "text", "level": 1, "size": 240, "transition": "signpost" },
      { "id": "proof", "about": "Compare p95 times before and after caching.", "role": "proof", "mode": "table", "level": 1, "size": 120, "transition": "preview" },
      { "id": "action", "about": "Enable the shared cache flag in ci.toml.", "role": "action", "mode": "text", "level": 1, "size": 70 }
    ]
  },
  "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
}
```

### `outline.plan` (model-made with contracted `story.arc`)

```json
{
  "topic": "Keynote outline on why factories keep chains",
  "title": "Every work keeps its chain",
  "audience": "Designers and engineers",
  "aim": "persuade",
  "progression": "motivated",
  "flow": "linear",
  "unit": "seconds",
  "size": [280, 320],
  "story": {
    "topic": "A single bad slide traced back to an old description",
    "rough": false
  },
  "seed": 42,
  "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" }
}
```
