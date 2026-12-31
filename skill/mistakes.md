# Typical mistakes with outlines

Handed to a fresh blind critic only (`cgs` `docs/LAYOUT.md`). Every entry reports what goes wrong, how to spot it, and what to do.

## 1. Slow roll or throat-clearing opener
- **what goes wrong**: Opening with greetings, disclaimers, or generic background before establishing why the work matters now (`cdso/guide.md`, `cdss/guide.md`).
- **how to spot it**: Delete the first part mentally; if the real point only starts in part 2, part 1 is filler.
- **what to do**: Open with a concrete `hook` or `answer-first` `claim` that earns attention in the first slot.

## 2. Role blur and overloaded sections
- **what goes wrong**: Packing problem framing, solution, proof, and call to action into one sprawling part instead of giving each part one clear `role` (`cdso/guide.md`, `cdsq/checks/outline.toml`).
- **how to spot it**: Try naming each part's job in one word (`hook`, `problem`, `proof`, `action`); if a part needs "and" across distinct moves, it is blurred.
- **what to do**: Split mixed sections so each part carries one primary `role` and clear `about` purpose.

## 3. Budget drift and starved or bloated shares
- **what goes wrong**: Total `size` drifts outside `[min, max]`, one middle `elaboration` swallows nearly the whole budget, or `hook`/`action` are squeezed too thin (`cdso/form.toml`, `cdsq/checks/outline.toml`).
- **how to spot it**: Sum the spine part lengths and check each part's percentage `share` against the `cdso` entry and `aim`.
- **what to do**: Rebalance part sizes so spine shares cover 100%, `level >= 2` linear children fit inside their parent's budget, and `branching` drill-downs stay off-spine (`share = 0`).

## 4. Stacked same-mode monotony
- **what goes wrong**: Chaining consecutive `speech` or dense `text` parts without alternating `visual`, `demo`, `table`, or intentional `break` (`cdso/guide.md`).
- **how to spot it**: Scan the `mode` column from top to bottom; two or more heavy spoken/prose blocks in a row without relief signal flat pacing.
- **what to do**: Alternate delivery modes (`demo`, `visual`, `table`, `break`) or add a deliberate `transition`/`pause` slot where allowed.

## 5. Progression mismatch and spoiled payoff
- **what goes wrong**: Claiming `problem-solution` or `motivated` while giving away the answer in part 1, or claiming `answer-first` while hiding the main conclusion at the end (`cdso/guide.md`).
- **how to spot it**: List the part `role`s in order and check whether they match the declared `progression` (`imrad`, `comparative`, `chronological`, `answer-first`, etc.).
- **what to do**: Reorder parts to fit the declared `progression` cleanly instead of mixing incompatible arcs.

## 6. Misplaced transitions or broken branching flow
- **what goes wrong**: Placing a `transition` on the final part, at the end of a `branching` drill-down stack, or inside a `random-access` reference outline (`cdso/form.toml`).
- **how to spot it**: Inspect `transition` on the last part, on `level >= 2` branch ends, and on every part when `flow = "random-access"`.
- **what to do**: Omit `transition` at final parts, branch ends, and throughout `random-access` outlines; use a standalone `role = "transition"` / `mode = "break"` part only when a divider needs its own budget.

## 7. Template symmetry across unrelated orders
- **what goes wrong**: Reusing identical generic headings (`Introduction`, `Body`, `Conclusion`) and uniform vague purposes so two unrelated outlines look interchangeable.
- **how to spot it**: Cover the title and read only the part `about` lines; if they could describe any topic, the outline is a generic template.
- **what to do**: Write concrete, topic-specific `about` purposes and notes anchored in the brief's facts and `signature` move.

## 8. Useless or drifted part marks
- **what goes wrong**: Downstream compositions (`cgsb`, `cgsd`, `cgsr`, `cgsk`, `cgsp`) cannot contract parts because `part` marks lack actionable `words` (purpose), wrong `length`, or mismatched `MarkKind` (`KINDS.md`).
- **how to spot it**: Compare `marks` in `chain.toml` against `outline.json` parts: check that every part has a `part:<id>` mark with exact length and clear purpose.
- **what to do**: Emit `part` and `part:<id>` marks directly from the validated outline parts with matching `MarkKind` (`time` for seconds, `page` for pages, `place` otherwise), cumulative position, length, and purpose.

## 9. Derived description overriding the person's verbatim words
- **what goes wrong**: Following an inherited `cdso` default (`size`, `aim`, `progression`, or `never`) when the person's verbatim `words` explicitly asked for something different (`CONCEPT.md`, `LAYOUT.md`).
- **how to spot it**: Compare `person_words` in `notes.md` / `chain.toml` against the generated `outline.json` and `outline.md`.
- **what to do**: Let the person's verbatim `words` win wherever they disagree with derived description fields.

## 10. Moralizing closer or dropped story beats
- **what goes wrong**: Adding a redundant recap after the final `action` close, or omitting key turning points when a `story.arc` was supplied (`cdss/guide.md`, `cdso/guide.md`).
- **how to spot it**: Check the final part for tacked-on summary fluff, and verify every `story.arc` `beat` mark is accounted for in the outline parts.
- **what to do**: End cleanly on the final functional role and map every required story beat to an outline part.
