//! Prompt compiler for `cgso` (`text-generation`). Joins brief, `cds` descriptions
//! (`outline`, optional `brand` and `tone` via `cgs-tone`), story context, inputs and person's
//! verbatim words. A prompting sheet's rules speak to whoever writes a prompt, so this code follows
//! them (`Generator::prompting_rules`) and never prints them.

use cgs::answer;
use cgs::models::ModelInput;
use cgs::noun::PersonNote;

use crate::brief::{Brief, OutlineDraft, OutlineSizedWordsAnswer, OutlineWordsAnswer};
use crate::outline::{OutlineSkeleton, SkeletonMode, StoryContext, lay_out_skeleton};
use crate::style::{EffectivePlan, FieldExampleOverride, ResolvedExample};

fn push_examples_and_overrides(
    lines: &mut Vec<String>,
    words: &[(String, String)],
    examples: &[ResolvedExample],
    overrides: &[FieldExampleOverride],
) {
    for (lvl, txt) in words {
        lines.push(format!("Design note ({lvl}): {txt}"));
    }
    for ex in examples {
        let polarity = if ex.like { "like" } else { "not like" };
        let shows = if ex.shows.is_empty() {
            "whole impression".to_owned()
        } else {
            ex.shows.join(", ")
        };
        let mut line = format!("Example {} ({polarity}, shows {shows}): {}", ex.id, ex.note);
        for (path, excerpt) in &ex.excerpts {
            line.push_str(&format!("\n  [{path}]: {excerpt}"));
        }
        lines.push(line);
    }
    for ov in overrides {
        let target = match &ov.part {
            Some(p) => format!("{}.part[{}].{}", ov.category, p, ov.field),
            None => format!("{}.{}", ov.category, ov.field),
        };
        lines.push(format!(
            "Example override for {target} ({} @ {}): {}",
            ov.id, ov.level, ov.note
        ));
    }
}

/// Joins brief, `cds` descriptions, person's verbatim words, story context, inputs and, on a second
/// try, `Make::again` into one `text-generation` prompt.
#[allow(clippy::too_many_arguments)]
pub fn compile(
    brief: &Brief,
    plan: &EffectivePlan,
    order_words: Option<&str>,
    person_words: &[PersonNote],
    story: Option<&StoryContext>,
    inputs: &[ModelInput],
    again: Option<&str>,
) -> String {
    let skeleton = lay_out_skeleton(plan, brief);
    compile_with_skeleton(
        brief,
        plan,
        order_words,
        person_words,
        story,
        inputs,
        again,
        skeleton.as_ref(),
    )
}

/// Like [`compile`], reusing an already-laid-out [`OutlineSkeleton`].
#[allow(clippy::too_many_arguments)]
pub fn compile_with_skeleton(
    brief: &Brief,
    plan: &EffectivePlan,
    order_words: Option<&str>,
    person_words: &[PersonNote],
    story: Option<&StoryContext>,
    inputs: &[ModelInput],
    again: Option<&str>,
    skeleton: Option<&OutlineSkeleton>,
) -> String {
    let mut sections = Vec::new();

    // 1. Person's verbatim words win over derived description fields.
    let mut verbatim = Vec::new();
    if let Some(w) = order_words.map(str::trim).filter(|s| !s.is_empty()) {
        verbatim.push(w.to_owned());
    }
    for note in person_words {
        let t = note.text.trim();
        if !t.is_empty() && !verbatim.iter().any(|existing| existing == t) {
            verbatim.push(t.to_owned());
        }
    }
    if !verbatim.is_empty() {
        sections.push(format!(
            "Person's verbatim words (where these disagree with any derived description field below, the person's words win):\n{}",
            verbatim.join("\n")
        ));
    }

    // 2. Order brief.
    let mut order_lines = vec![format!("Topic: {}", brief.topic.trim())];
    if let Some(title) = brief
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        order_lines.push(format!("Title: {title}"));
    }
    if let Some(aud) = brief
        .audience
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        order_lines.push(format!("Audience: {aud}"));
    }
    if let Some(goal) = brief
        .goal
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        order_lines.push(format!("Goal: {goal}"));
    }
    if !brief.facts.is_empty() {
        order_lines.push(format!("Facts to cover:\n- {}", brief.facts.join("\n- ")));
    }
    if !brief.parts.is_empty() {
        let hints: Vec<String> = brief
            .parts
            .iter()
            .map(|p| {
                let mut tags = Vec::new();
                if let Some(r) = &p.role {
                    tags.push(format!("role={r}"));
                }
                if let Some(m) = &p.mode {
                    tags.push(format!("mode={m}"));
                }
                if let Some(l) = p.level {
                    tags.push(format!("level={l}"));
                }
                if let Some(sz) = p.size {
                    let [a, b] = sz.as_range();
                    tags.push(format!("size=[{a}, {b}] {}", plan.unit));
                }
                if !p.beats.is_empty() {
                    tags.push(format!("beats=[{}]", p.beats.join(", ")));
                }
                if tags.is_empty() {
                    format!("- {}: {}", p.id, p.about)
                } else {
                    format!("- {} ({}): {}", p.id, tags.join(", "), p.about)
                }
            })
            .collect();
        order_lines.push(format!("Requested parts:\n{}", hints.join("\n")));
    }
    if plan.rough {
        order_lines.push(
            "Rough mode: produce a fast structural skeleton with complete part ids, purposes, and lengths."
                .to_owned(),
        );
    }
    sections.push(format!("Order brief:\n{}", order_lines.join("\n")));

    // 3. Resolved `cdso` outline description.
    let res = &plan.resolved;
    let mut design_lines = vec![format!("Description: {}", plan.description_name)];
    if let Some(about) = &res.entry_about {
        design_lines.push(format!("Entry intent: {about}"));
    }
    if !res.character.is_empty() {
        design_lines.push(format!(
            "Character (strongest first): {}",
            res.character.join(", ")
        ));
    }
    if let Some(sig) = &res.signature {
        design_lines.push(format!("Signature move: {sig}"));
    }
    if !res.never.is_empty() {
        design_lines.push(format!("Never permit:\n- {}", res.never.join("\n- ")));
    }
    design_lines.push(format!("Aim: {}", plan.aim));
    if let Some(prog) = &plan.progression {
        design_lines.push(format!("Progression: {prog}"));
    }
    design_lines.push(format!("Flow: {}", plan.flow.as_str()));
    design_lines.push(format!("Unit: {}", plan.unit));
    if let Some([min, max]) = plan.size {
        design_lines.push(format!("Total size budget: {min}..={max} {}", plan.unit));
    }
    if let Some(skel) = skeleton {
        let mut skel_lines = Vec::new();
        if let Some(total) = skel.total_size {
            skel_lines.push(format!("Laid-out total: {total} {}", plan.unit));
        }
        for p in &skel.parts {
            let mut attrs = vec![format!("level={}", p.level)];
            if let Some(pres) = &p.presence {
                attrs.push(format!("presence={pres}"));
            }
            if let Some(r) = &p.role {
                attrs.push(format!("role={r}"));
            }
            if let Some(m) = &p.mode {
                attrs.push(format!("mode={m}"));
            }
            if let Some(sz) = p.size {
                attrs.push(format!("size={sz} {}", plan.unit));
            } else if let Some([a, b]) = p.part_size {
                attrs.push(format!("part-size={a}..={b} {}", plan.unit));
            }
            if let Some(sh) = p.share {
                attrs.push(format!("share={sh:.1}%"));
            } else if let Some([a, b]) = p.share_range {
                attrs.push(format!("share={a:.0}..={b:.0}%"));
            }
            if let Some(tr) = &p.transition {
                attrs.push(format!("transition={tr}"));
            }
            let mut line = format!("- {} ({}): {}", p.id, attrs.join(", "), p.template_about);
            if let Some(words) = &p.brief_about {
                line.push_str(&format!(" [brief: {words}]"));
            }
            skel_lines.push(line);
        }
        design_lines.push(format!(
            "Laid-out skeleton (keep every part id and order; fill in the words for each part):\n{}",
            skel_lines.join("\n")
        ));
    } else if !res.parts.is_empty() {
        let slot_lines: Vec<String> = res
            .parts
            .iter()
            .map(|p| {
                format!(
                    "- {} (level={}, presence={}): {}",
                    p.id,
                    p.level,
                    p.presence.as_str(),
                    p.about
                )
            })
            .collect();
        design_lines.push(format!(
            "Template parts in order:\n{}",
            slot_lines.join("\n")
        ));
    }
    push_examples_and_overrides(
        &mut design_lines,
        &res.words,
        &res.examples,
        &res.example_overrides,
    );
    sections.push(format!("Outline design:\n{}", design_lines.join("\n")));

    if let Some(brand) = &res.brand {
        let mut b_lines = vec![format!("Description: {}", brand.description_name)];
        if let Some(about) = &brand.entry_about {
            b_lines.push(format!("Entry intent: {about}"));
        }
        if !brand.character.is_empty() {
            b_lines.push(format!(
                "Character (strongest first): {}",
                brand.character.join(", ")
            ));
        }
        if let Some(sig) = &brand.signature {
            b_lines.push(format!("Signature move: {sig}"));
        }
        if !brand.never.is_empty() {
            b_lines.push(format!("Never permit:\n- {}", brand.never.join("\n- ")));
        }
        if let Some(name) = &brand.display_name {
            b_lines.push(format!("Display name: {name}"));
        }
        if let Some(slogan) = &brand.slogan {
            b_lines.push(format!("Slogan: {slogan}"));
        }
        if let Some(short) = &brand.short_name {
            b_lines.push(format!("Short name: {short}"));
        }
        push_examples_and_overrides(
            &mut b_lines,
            &brand.words,
            &brand.examples,
            &brand.example_overrides,
        );
        sections.push(format!("Brand design:\n{}", b_lines.join("\n")));
    }

    let tone_lines = res.tone.instructions();
    if res.tone_description_name.is_some()
        || !tone_lines.is_empty()
        || !res.tone_words.is_empty()
        || !res.tone_examples.is_empty()
    {
        let mut t_lines = Vec::new();
        if let Some(desc) = &res.tone_description_name {
            t_lines.push(format!("Description: {desc}"));
        }
        if let Some(about) = &res.tone_entry_about {
            t_lines.push(format!("Entry intent: {about}"));
        }
        t_lines.extend(tone_lines);
        push_examples_and_overrides(&mut t_lines, &res.tone_words, &res.tone_examples, &[]);
        sections.push(format!("Tone design:\n{}", t_lines.join("\n")));
    }

    // 4. Story arc part / input if present.
    if let Some(story) = story {
        let mut s_lines = Vec::new();
        if let Some(w) = &story.work {
            s_lines.push(format!("Story work: {w}"));
        }
        if !story.beats.is_empty() {
            s_lines.push(format!("Story beats: {}", story.beats.join(", ")));
        }
        if !story.summary_lines.is_empty() {
            s_lines.push(story.summary_lines.join("\n"));
        }
        sections.push(format!("Story arc:\n{}", s_lines.join("\n")));
    }

    // 5. Additional inputs with their roles.
    if !inputs.is_empty() {
        let listed: Vec<String> = inputs
            .iter()
            .map(|i| format!("- {} ({}, {})", i.path, i.role, i.media_type))
            .collect();
        sections.push(format!("Attached inputs:\n{}", listed.join("\n")));
    }

    // 6. Required JSON output form from `cgs::answer::shape_of`.
    let shape = match skeleton.as_ref().map(|s| s.mode) {
        Some(SkeletonMode::WordsOnly) => answer::shape_of::<OutlineWordsAnswer>(),
        Some(SkeletonMode::WordsAndSizes) => answer::shape_of::<OutlineSizedWordsAnswer>(),
        None => answer::shape_of::<OutlineDraft>(),
    };
    sections.push(format!("Output format:\n{shape}"));

    // The root's words for a second try, at the very end and as they are.
    if let Some(again) = again {
        sections.push(again.to_owned());
    }

    sections.join("\n\n")
}
