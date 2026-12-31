//! The `cgso` implementation of `cgs::kit::Generator`.

use std::collections::{BTreeMap, BTreeSet};

use cgs::descriptions::Uses;
use cgs::kit::{Check, Generator, InputBlob, Made, MadeOutput, Make, caller_written_value};
use cgs::models::{Ask, CommonRules, ModelInput, ModelProfile, common_rules};
use cgs::noun::{
    By, CheckDecl, Declaration, Determinism, KindDecl, Mark, MarkDecl, MarkKind, MarkPosition,
    Styles,
};
use cgs::parts::{PartOrder, PartWork};
use cgs::{CONTRACT, Refusal, Result};
use serde_json::{Map, Value, json};

use crate::brief::{self, Brief, KIND, WrittenOutline};
use crate::checks;
use crate::outline::{
    ModelParseOutcome, OutlineDoc, StoryContext, build_marks, draft_from_written, lay_out_skeleton,
    normalize_doc, read_model_answer, skeleton_direct_draft, to_markdown,
};
use crate::prompt;
use crate::style::{EffectivePlan, ResolvedOutline};

pub const USES_TOML: &str = include_str!("../uses.toml");
pub const MISTAKES_MD: &str = include_str!("../skill/mistakes.md");

const STORY_KIND: &str = "story.arc";

/// Outline planner (`outline.plan`).
pub struct Outlines;

impl Generator for Outlines {
    fn declaration(&self) -> Declaration {
        Declaration {
            contract: CONTRACT,
            letter: "o".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            kinds: vec![KindDecl {
                kind: KIND.to_owned(),
                brief: brief::schema_for(KIND).expect("valid outline.plan schema"),
                styles: Styles::none(),
                presets: BTreeMap::new(),
                determinism: Determinism::Recorded,
                needs: vec![STORY_KIND.to_owned()],
                marks: vec![MarkDecl::new("part", MarkKind::Place)],
                rough: true,
            }],
            checks: checks::CHECKS
                .iter()
                .map(|&(id, code)| CheckDecl {
                    id: id.to_owned(),
                    code,
                    answers: checks::cdsq_answers(id),
                })
                .collect(),
        }
    }

    fn corrects_itself(&self) -> bool {
        false
    }

    /// The rules `prompt::compile` and the call around it follow. `few-shot-consistent-format`
    /// is not among them: the answer form shows one example, not a few varied ones, and the
    /// examples of a description are there for design and not for the format.
    fn prompting_rules(&self) -> &'static [&'static str] {
        &[
            // The plan asked for is the product; nothing asks for the model's own steps.
            "skip-visible-cot",
            // No tools are declared; the outline is asked for as a JSON reply, not as a tool call.
            "no-raw-json-tool-calls",
            // Sections are joined with blank lines; no tool calls follow them.
            "separate-pre-tool-instructions",
            // A word budget is that of the outlined work, which the model does not write.
            "no-fixed-length-targets",
            // Brief, design, story, person's words and faults all stand in the prompt.
            "supply-needed-context",
            // The story is a part of its own; one request writes the one outline.
            "decompose-complex-tasks",
            // An outline is part ids, purposes and sizes, never the full text.
            "think-less-for-long-outputs",
        ]
    }

    fn uses(&self) -> Result<Option<Uses>> {
        Uses::from_toml(USES_TOML).map(Some)
    }

    fn mistakes(&self) -> Result<Option<String>> {
        Ok(Some(MISTAKES_MD.to_owned()))
    }

    fn build_commit(&self) -> Option<&'static str> {
        option_env!("CGS_BUILD_COMMIT")
    }

    fn checks(&self) -> Vec<Box<dyn Check>> {
        checks::all()
    }

    fn assemble(&self, make: &Make<'_>) -> Result<Made> {
        let brief = Brief::from_map(&make.order.brief)?;
        let caller_written = caller_written_value(make)?;
        if !make.order.rough && brief.story.as_ref().is_some_and(|s| s.rough == Some(true)) {
            return Err(Refusal::invalid(
                "finished order (rough=false) cannot request a rough story part (brief.story.rough=true)",
            ));
        }
        let has_story_input = make.inputs.get("story").is_some_and(|v| !v.is_empty());
        if brief.story.is_some() && has_story_input {
            return Err(Refusal::invalid(
                "specify either brief.story or a story input, not both",
            ));
        }

        let resolved = ResolvedOutline::from_entries_with_usual(
            make.entries,
            make.order.language.as_deref(),
            make.design.usual(),
        )?;
        let mut plan = resolved.into_plan(&brief, make.order.rough);

        let needs_story =
            brief.story.is_some() || (!has_story_input && make.order.entries.contains_key("story"));

        // Perform all local validation and root prompting resolution before spending on `story.arc`
        // or calling a model.
        enum ExecMode<'a> {
            Written(crate::brief::OutlineDraft),
            SkeletonDirect(crate::brief::OutlineDraft),
            Model {
                models: &'a cgs::models::ModelCall<'a>,
                inputs: Vec<ModelInput>,
                prompting: Box<ResolvedPrompting>,
            },
        }

        let initial_skeleton = lay_out_skeleton(&plan, &brief);
        let has_non_story_inputs = make
            .inputs
            .iter()
            .any(|(role, blobs)| role != "story" && !blobs.is_empty());
        let has_order_words = make
            .order
            .words
            .as_deref()
            .is_some_and(|w| !w.trim().is_empty());
        let direct_skeleton = initial_skeleton.as_ref().filter(|skel| {
            skel.is_complete_without_model()
                && !skel.has_unmapped_brief_parts
                && brief.facts.is_empty()
                && !has_order_words
                && !has_non_story_inputs
        });
        let exec_mode = if let Some(written_val) = caller_written {
            let written: WrittenOutline = serde_json::from_value(written_val.clone())
                .map_err(|e| Refusal::invalid(format!("brief.written: {e}")))?;
            ExecMode::Written(draft_from_written(&written, &plan, &brief)?)
        } else if let Some(skel) = direct_skeleton {
            ExecMode::SkeletonDirect(skeleton_direct_draft(skel, &brief))
        } else {
            let models = make.models.ok_or_else(|| {
                Refusal::unavailable(
                    "an outline is made by a model unless brief.written is given, and no model port was provided",
                )
            })?;
            let model_inputs = collect_model_inputs(make.inputs)?;
            let prompting = Box::new(resolve_prompting(make, &mut plan, &brief, &model_inputs)?);
            ExecMode::Model {
                models,
                inputs: model_inputs,
                prompting,
            }
        };

        let mut settings = Map::new();
        settings.insert("rough".to_owned(), json!(plan.rough));
        settings.insert("description".to_owned(), json!(plan.description_name));
        settings.insert("aim".to_owned(), json!(plan.aim));
        if let Some(prog) = &plan.progression {
            settings.insert("progression".to_owned(), json!(prog));
        }
        settings.insert("flow".to_owned(), json!(plan.flow.as_str()));
        settings.insert("unit".to_owned(), json!(plan.unit));
        if let Some(sz) = plan.size {
            settings.insert("size".to_owned(), json!(sz));
        }
        match &exec_mode {
            ExecMode::Written(_) => {
                settings.insert("written".to_owned(), json!(true));
                settings.insert("writtenBy".to_owned(), json!("caller"));
            }
            ExecMode::SkeletonDirect(_) => {
                settings.insert("skeleton".to_owned(), json!(true));
            }
            ExecMode::Model { .. } => {}
        }

        let story_ctx = resolve_story(make, &brief, needs_story)?;

        let lang = make
            .order
            .language
            .clone()
            .or_else(|| plan.resolved.tone_language_tag().map(str::to_owned))
            .unwrap_or_else(|| "und".to_owned());

        let (draft, compiled_prompt, is_written) = match exec_mode {
            ExecMode::Written(d) => (d, None, true),
            ExecMode::SkeletonDirect(d) => (d, None, false),
            ExecMode::Model {
                models,
                inputs: model_inputs,
                prompting,
            } => {
                match (&prompting.sheet, &prompting.common) {
                    (Some(s), _) => {
                        settings.insert(
                            "modelProfile".to_owned(),
                            json!(format!("{} ({})", s.model, s.revision)),
                        );
                    }
                    (None, Some(_)) => {
                        settings.insert("modelProfile".to_owned(), json!("common"));
                    }
                    (None, None) => {
                        settings.insert("modelProfile".to_owned(), Value::Null);
                    }
                }
                let skeleton = lay_out_skeleton(&plan, &brief);
                if skeleton.is_some() {
                    settings.insert("skeleton".to_owned(), json!(true));
                }
                let prompt_text = prompt::compile_with_skeleton(
                    &brief,
                    &plan,
                    make.order.words.as_deref(),
                    make.person_words,
                    story_ctx.as_ref(),
                    &model_inputs,
                    make.again().as_deref(),
                    skeleton.as_ref(),
                );
                let answer = models.call(Ask {
                    kind: "text-generation".to_owned(),
                    model: prompting.selected_model(),
                    brief: prompt_text.clone(),
                    inputs: model_inputs,
                    want: None,
                    seed: brief.seed,
                })?;
                let file = answer.one()?;
                if let Some(mt) = file.media_type.as_deref()
                    && !matches!(mt, "application/json" | "text/markdown" | "text/plain")
                {
                    return Err(Refusal::conflict(format!(
                        "wrong file type {mt:?} for text-generation outline (expected application/json, text/markdown, or text/plain)"
                    )));
                }
                match read_model_answer(&file.bytes, skeleton.as_ref()) {
                    ModelParseOutcome::Draft(draft) => (draft, Some(prompt_text), false),
                    ModelParseOutcome::Faults(_) => {
                        let raw_bytes = if file.bytes.is_empty() {
                            b" ".to_vec()
                        } else {
                            file.bytes.clone()
                        };
                        let alt_text = brief.alt.clone().unwrap_or_else(|| {
                            brief.title.clone().unwrap_or_else(|| brief.topic.clone())
                        });
                        return Ok(Made {
                            outputs: vec![MadeOutput {
                                role: "outline".to_owned(),
                                bytes: raw_bytes,
                                media_type: "text/plain".to_owned(),
                                pixels: None,
                                duration_ms: None,
                            }],
                            alt: BTreeMap::from([(lang, alt_text)]),
                            captions: Vec::new(),
                            language: make.order.language.clone(),
                            rights: brief.rights.into(),
                            people: Vec::new(),
                            settings,
                            prompt: Some(prompt_text),
                            seed: brief.seed,
                            by: By::CODE,
                            used_fields: plan.resolved.used_fields,
                            not_followed: plan.resolved.not_followed,
                            adjustments: Vec::new(),
                            check_results: Vec::new(),
                            marks: vec![Mark {
                                id: "part".to_owned(),
                                kind: MarkKind::Place,
                                position: MarkPosition::Number(0),
                                length: Some(0),
                                words: Some("pending valid outline".to_owned()),
                            }],
                        });
                    }
                }
            }
        };

        let doc: OutlineDoc = normalize_doc(draft, &plan, &brief, story_ctx.as_ref());
        let json_bytes = serde_json::to_vec_pretty(&doc)
            .map(|mut b| {
                b.push(b'\n');
                b
            })
            .map_err(|e| Refusal::unavailable(format!("cannot serialize outline JSON: {e}")))?;
        let md_text = to_markdown(&doc);
        let marks = build_marks(&doc);

        let alt_text = brief.alt.clone().unwrap_or_else(|| {
            format!(
                "{}: {} ({} parts, {} {})",
                doc.title,
                doc.aim,
                doc.parts.len(),
                doc.total_size,
                doc.unit
            )
        });

        let outputs = vec![
            MadeOutput {
                role: "outline".to_owned(),
                bytes: json_bytes,
                media_type: "application/json".to_owned(),
                pixels: None,
                duration_ms: None,
            },
            MadeOutput {
                role: "outline".to_owned(),
                bytes: md_text.into_bytes(),
                media_type: "text/markdown".to_owned(),
                pixels: None,
                duration_ms: None,
            },
        ];

        if is_written {
            let mut made =
                Made::written_outputs(outputs, brief.rights.into(), make.order.language.clone());
            made.alt = BTreeMap::from([(lang, alt_text)]);
            made.settings = settings;
            made.used_fields = plan.resolved.used_fields;
            made.not_followed = plan.resolved.not_followed;
            made.marks = marks;
            return Ok(made);
        }

        Ok(Made {
            outputs,
            alt: BTreeMap::from([(lang, alt_text)]),
            captions: Vec::new(),
            language: make.order.language.clone(),
            rights: brief.rights.into(),
            people: Vec::new(),
            settings,
            prompt: compiled_prompt,
            seed: brief.seed,
            by: By::CODE,
            used_fields: plan.resolved.used_fields,
            not_followed: plan.resolved.not_followed,
            adjustments: Vec::new(),
            check_results: Vec::new(),
            marks,
        })
    }
}

struct ResolvedPrompting {
    sheet: Option<ModelProfile>,
    common: Option<CommonRules>,
}

impl ResolvedPrompting {
    fn selected_model(&self) -> Option<String> {
        self.sheet.as_ref().map(|s| s.model.clone())
    }
}

fn check_pre_story_profile(
    label: &str,
    limits: &cgs::models::ProfileLimits,
    cannot: &[String],
    brief: &Brief,
    inputs: &[ModelInput],
) -> Result<()> {
    if brief.seed.is_some() && cannot.iter().any(|c| c == "seed") {
        return Err(Refusal::invalid(format!("{label}: cannot set seed")));
    }
    if !inputs.is_empty() && cannot.iter().any(|c| c == "inputs") {
        return Err(Refusal::invalid(format!("{label}: cannot accept inputs")));
    }
    if let Some(max_inputs) = limits.inputs
        && inputs.len() > max_inputs as usize
    {
        return Err(Refusal::invalid(format!(
            "{label}: {} inputs exceed limit of {max_inputs}",
            inputs.len()
        )));
    }
    for input in inputs {
        if cannot.iter().any(|c| c == &input.role) {
            return Err(Refusal::invalid(format!(
                "{label}: input role {:?} is unsupported",
                input.role
            )));
        }
    }
    Ok(())
}

fn resolve_prompting(
    make: &Make<'_>,
    plan: &mut EffectivePlan,
    brief: &Brief,
    inputs: &[ModelInput],
) -> Result<ResolvedPrompting> {
    let mut sheets = make.sheets("text-generation")?;
    let (sheet, common) = if sheets.len() == 1 || (make.order.model.is_some() && !sheets.is_empty())
    {
        let pos = make
            .order
            .model
            .as_deref()
            .and_then(|m| sheets.iter().position(|s| s.model == m))
            .unwrap_or(0);
        let chosen = sheets.remove(pos);
        make.follow_sheet(&chosen);
        check_pre_story_profile(
            &format!("sheet {}", chosen.model),
            &chosen.limits,
            &chosen.cannot,
            brief,
            inputs,
        )?;
        (Some(chosen), None)
    } else {
        let c = common_rules(&sheets);
        if let Some(common) = &c {
            check_pre_story_profile(
                "common prompting rules",
                &common.limits,
                &common.cannot,
                brief,
                inputs,
            )?;
        }
        (None, c)
    };

    let unsupported = if let Some(s) = &sheet {
        make.unsupported_for_sheet(s)
    } else if let Some(c) = &common {
        make.unsupported_for_common(c)
    } else {
        Vec::new()
    };

    for item in unsupported {
        plan.clear_followed_field(&item.category, &item.field);
        if !plan
            .resolved
            .not_followed
            .iter()
            .any(|nf| nf.category == item.category && nf.field == item.field)
        {
            plan.resolved.not_followed.push(item);
        }
    }

    Ok(ResolvedPrompting { sheet, common })
}

fn push_unique_beat(beats: &mut Vec<String>, id: &str) {
    let trimmed = id.trim();
    if !trimmed.is_empty() && !beats.iter().any(|b| b == trimmed) {
        beats.push(trimmed.to_owned());
    }
}

fn extract_story_json_beats(
    bytes: &[u8],
    beats: &mut Vec<String>,
    summary_lines: &mut Vec<String>,
) -> bool {
    let Ok(val) = serde_json::from_slice::<Value>(bytes) else {
        return false;
    };
    let Some(arr) = val.get("beats").and_then(|v| v.as_array()) else {
        return false;
    };
    for item in arr {
        if let Some(s) = item.as_str() {
            push_unique_beat(beats, s);
        } else if let Some(obj) = item.as_object()
            && let Some(id) = obj.get("id").and_then(|v| v.as_str())
        {
            push_unique_beat(beats, id);
            let title = obj.get("title").and_then(|v| v.as_str()).unwrap_or("");
            let turn = obj.get("turn").and_then(|v| v.as_str()).unwrap_or("");
            let desc = match (title.is_empty(), turn.is_empty()) {
                (false, false) => format!("- Beat {id} ({title}): {turn}"),
                (false, true) => format!("- Beat {id}: {title}"),
                (true, false) => format!("- Beat {id}: {turn}"),
                (true, true) => String::new(),
            };
            if !desc.is_empty() {
                summary_lines.push(desc);
            }
        }
    }
    true
}

fn resolve_story(
    make: &Make<'_>,
    brief: &Brief,
    needs_story: bool,
) -> Result<Option<StoryContext>> {
    if needs_story {
        let story_spec = brief.story.as_ref();
        let parts = make.parts.ok_or_else(|| {
            Refusal::unavailable("story.arc part requires make.parts, but no parts port was given")
        })?;
        let mut order = PartOrder::new("story", STORY_KIND).with_need_mark("beat", None);
        if let Some(entry) = story_spec
            .and_then(|s| s.entry.as_ref())
            .or_else(|| make.order.entries.get("story"))
        {
            order = order.with_entry("story", entry.clone());
        }
        if let Some(style) = story_spec
            .and_then(|s| s.style.as_ref())
            .or(make.order.style.as_ref())
        {
            order = order.with_style(style.clone());
        }
        if let Some(words) = story_spec
            .and_then(|s| s.words.as_ref())
            .or(make.order.words.as_ref())
        {
            order = order.with_words(words.clone());
        }
        if let Some(share) = story_spec.and_then(|s| s.share.as_ref()) {
            order = order.with_share(share.clone());
        }
        if make.order.rough || story_spec.and_then(|s| s.rough) == Some(true) {
            order = order.rough();
        }
        let child_brief = if let Some(b) = story_spec.and_then(|s| s.brief.as_ref()) {
            b.clone()
        } else {
            // Align synthesized story brief with neighbour `cgss` (`title`, `premise`, `rights`).
            let mut b = Map::new();
            let title = brief.title.as_deref().unwrap_or(brief.topic.as_str());
            let premise = story_spec
                .and_then(|s| s.topic.as_deref())
                .unwrap_or(brief.topic.as_str());
            b.insert("title".to_owned(), json!(title));
            b.insert("premise".to_owned(), json!(premise));
            b.insert("rights".to_owned(), json!(brief.rights));
            b
        };
        order = order.with_brief(child_brief);
        let results = parts.order(&[order])?;
        let pw = results.require("story")?;
        return story_from_part(pw).map(Some);
    }

    if let Some(blobs) = make.inputs.get("story")
        && !blobs.is_empty()
    {
        return Ok(Some(story_from_blobs(blobs)));
    }
    Ok(None)
}

fn story_from_part(pw: &PartWork) -> Result<StoryContext> {
    let mut beats = Vec::new();
    let mut summary_lines = Vec::new();
    for m in &pw.marks {
        if let Some(beat_id) = m.id.strip_prefix("beat:") {
            push_unique_beat(&mut beats, beat_id);
            if let Some(w) = &m.words {
                summary_lines.push(format!("- Beat {beat_id}: {w}"));
            }
        } else if m.id == "beat"
            && let Some(w) = &m.words
        {
            summary_lines.push(format!("Story summary: {w}"));
        }
    }
    if let Ok(bytes) = pw.read_output("story")
        && !extract_story_json_beats(&bytes, &mut beats, &mut summary_lines)
        && let Ok(text) = String::from_utf8(bytes)
    {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            summary_lines.push(trimmed.to_owned());
        }
    }
    Ok(StoryContext {
        work: Some(pw.work.clone()),
        version: Some(pw.version),
        beats,
        summary_lines,
    })
}

fn story_from_blobs(blobs: &[InputBlob]) -> StoryContext {
    let mut beats = Vec::new();
    let mut summary_lines = Vec::new();
    for b in blobs {
        if extract_story_json_beats(&b.bytes, &mut beats, &mut summary_lines) {
            continue;
        }
        if let Ok(text) = std::str::from_utf8(&b.bytes)
            && !text.trim().is_empty()
        {
            summary_lines.push(text.trim().to_owned());
        }
    }
    StoryContext {
        work: None,
        version: None,
        beats,
        summary_lines,
    }
}

fn ext_for_media(media_type: &str) -> &'static str {
    match media_type {
        "application/json" => "json",
        "text/markdown" => "md",
        "text/plain" => "txt",
        "text/csv" => "csv",
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        _ => "bin",
    }
}

fn collect_model_inputs(inputs: &BTreeMap<String, Vec<InputBlob>>) -> Result<Vec<ModelInput>> {
    let mut out = Vec::new();
    let mut used_paths = BTreeSet::new();
    for (role, blobs) in inputs {
        if role == "story" {
            continue;
        }
        for (idx, blob) in blobs.iter().enumerate() {
            let media_type = blob
                .output
                .as_ref()
                .map(|o| o.descriptor.media_type.clone())
                .unwrap_or_else(|| blob.descriptor.media_type.clone());
            let ext = ext_for_media(&media_type);
            let mut path = if blobs.len() == 1 {
                format!("{role}.{ext}")
            } else {
                format!("{role}-{}.{ext}", idx + 1)
            };
            while !used_paths.insert(path.clone()) {
                path = format!("{role}-{}.{ext}", used_paths.len() + 1);
            }
            out.push(ModelInput {
                path,
                media_type,
                role: role.clone(),
                bytes: blob.bytes.clone(),
                language: None,
            });
        }
    }
    Ok(out)
}
