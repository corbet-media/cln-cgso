use std::collections::BTreeMap;
use std::path::PathBuf;

use cgs::door::CommandDoor;
use cgs::kit;
use cgs::models::{FileCai, Wait};
use cgs::noun::{Digest, Order, OrderId};
use cgs::parts::LocalParts;
use cgs::store::{OrderState, Store, VersionQuery};
use cgso::Outlines;
use cgso::brief::Brief;
use cgso::outline::StoryContext;
use cgso::prompt;
use cgso::style::ResolvedOutline;
use serde_json::{Map, Value, json};

use crate::common::{
    DummyStory, FakeTextModel, StaticDoor, World, bundle_value, default_rights, make_order,
};

fn full_cdso_entry() -> Value {
    let part = |id: &str,
                about: &str,
                role: &str,
                mode: &str,
                psize: [u64; 2],
                share: [u64; 2],
                level: u64,
                tr: Option<&str>,
                pres: &str| {
        let mut fields = vec![
            json!({ "id": "role", "value": role, "level": "launch", "about": "role" }),
            json!({ "id": "mode", "value": mode, "level": "launch", "about": "mode" }),
            json!({ "id": "part-size", "value": psize, "level": "launch", "about": "part-size" }),
            json!({ "id": "share", "value": share, "level": "launch", "about": "share" }),
            json!({ "id": "level", "value": level, "level": "launch", "about": "level" }),
            json!({ "id": "presence", "value": pres, "level": "launch", "about": "presence" }),
        ];
        if let Some(t) = tr {
            fields.push(
                json!({ "id": "transition", "value": t, "level": "launch", "about": "transition" }),
            );
        }
        json!({
            "id": id,
            "about": about,
            "level": "launch",
            "fields": fields
        })
    };
    json!({
        "piece": "cdso",
        "commit": "4".repeat(40),
        "digest": Digest::of(b"cdso-launch").as_str(),
        "asked": "launch",
        "resolved": "launch",
        "about": "Short product launch showcase outline.",
        "state": "agreed",
        "fields": [
            { "id": "character", "value": ["brisk", "problem-first"], "level": "launch", "about": "character" },
            { "id": "signature", "value": "Opens on unassisted friction before naming the tool.", "level": "launch", "about": "signature" },
            { "id": "never", "value": ["greet the viewer"], "level": "launch", "about": "never" },
            { "id": "aim", "value": "showcase", "level": "launch", "about": "aim" },
            { "id": "progression", "value": "problem-solution", "level": "launch", "about": "progression" },
            { "id": "flow", "value": "linear", "level": "launch", "about": "flow" },
            { "id": "unit", "value": "seconds", "level": "launch", "about": "unit" },
            { "id": "size", "value": [55, 65], "level": "launch", "about": "size" }
        ],
        "parts": [
            part("hook", "Show the broken step", "hook", "visual", [5, 8], [8, 14], 1, Some("contrast"), "required"),
            part("demo", "Walk through the working replacement", "solution", "demo", [38, 46], [65, 78], 1, Some("signpost"), "required"),
            part("close", "State outcome and command", "action", "speech", [8, 14], [14, 24], 1, None, "required")
        ],
        "words": [{
            "level": "launch",
            "path": "entries/launch/words.md",
            "text": "Keep the opening concrete and never moralize at the end."
        }],
        "examples": [{
            "level": "launch",
            "id": "good-open",
            "shows": ["signature"],
            "like": true,
            "note": "Start on the stalled terminal.",
            "files": []
        }]
    })
}

fn full_cdsb_entry() -> Value {
    json!({
        "piece": "cdsb",
        "commit": "5".repeat(40),
        "digest": Digest::of(b"cdsb-launch").as_str(),
        "asked": "acme",
        "resolved": "acme",
        "about": "Acme house brand.",
        "state": "agreed",
        "fields": [
            { "id": "character", "value": ["crisp", "pragmatic"], "level": "acme", "about": "character" },
            { "id": "signature", "value": "Leads with verifiable latency benchmarks.", "level": "acme", "about": "signature" },
            { "id": "never", "value": ["use marketing superlatives"], "level": "acme", "about": "never" },
            { "id": "display-name", "value": "Acme Cloud", "level": "acme", "about": "display-name" },
            { "id": "slogan", "value": "Zero cold starts.", "level": "acme", "about": "slogan" },
            { "id": "short-name", "value": "Acme", "level": "acme", "about": "short-name" },
            { "id": "accent", "value": "#0066cc", "level": "acme", "about": "visual accent" }
        ],
        "parts": [],
        "words": [{
            "level": "acme",
            "path": "entries/acme/words.md",
            "text": "Refer to the product as Acme Cloud on first mention."
        }],
        "examples": []
    })
}

fn full_cdst_entry() -> Value {
    json!({
        "piece": "cdst",
        "commit": "6".repeat(40),
        "digest": Digest::of(b"cdst-launch").as_str(),
        "asked": "direct",
        "resolved": "direct",
        "about": "Direct engineering tone.",
        "state": "agreed",
        "fields": [
            { "id": "character", "value": ["matter-of-fact"], "level": "direct", "about": "character" },
            { "id": "signature", "value": "Short active clauses.", "level": "direct", "about": "signature" },
            { "id": "never", "value": ["hedge with maybe"], "level": "direct", "about": "never" },
            { "id": "formality", "value": "neutral", "level": "direct", "about": "formality" },
            { "id": "warmth", "value": "cool", "level": "direct", "about": "warmth" },
            { "id": "enthusiasm", "value": "restrained", "level": "direct", "about": "enthusiasm" },
            { "id": "respect", "value": "peer", "level": "direct", "about": "respect" },
            { "id": "directness", "value": "blunt", "level": "direct", "about": "directness" },
            { "id": "certainty", "value": "assertive", "level": "direct", "about": "certainty" },
            { "id": "speaker", "value": "systems engineer", "level": "direct", "about": "speaker" },
            { "id": "reader", "value": "release operator", "level": "direct", "about": "reader" },
            { "id": "address-form", "value": "second-person", "level": "direct", "about": "address-form" },
            { "id": "language-tag", "value": "en-GB", "level": "direct", "about": "language-tag" },
            { "id": "written-for", "value": "cli-readme", "level": "direct", "about": "written-for" },
            { "id": "sentence-structure", "value": "simple", "level": "direct", "about": "sentence-structure" },
            { "id": "grammatical-voice", "value": "active", "level": "direct", "about": "grammatical-voice" },
            { "id": "tense", "value": "present", "level": "direct", "about": "tense" },
            { "id": "vocabulary", "value": "technical", "level": "direct", "about": "vocabulary" },
            { "id": "concreteness", "value": "concrete", "level": "direct", "about": "concreteness" },
            { "id": "figurative-language", "value": "literal", "level": "direct", "about": "figurative-language" },
            { "id": "prefer-words", "value": ["deploy -> build", "guess -> measure"], "level": "direct", "about": "prefer-words" },
            { "id": "heading-case", "value": "sentence", "level": "direct", "about": "heading-case" },
            { "id": "list-use", "value": "list-heavy", "level": "direct", "about": "list-use" },
            { "id": "emoji", "value": "never", "level": "direct", "about": "emoji" }
        ],
        "parts": [],
        "words": [{
            "level": "direct",
            "path": "entries/direct/words.md",
            "text": "Prefer active verbs over nominalizations."
        }],
        "examples": []
    })
}

fn compile_from_entries(
    entries_map: Map<String, Value>,
    brief_val: Value,
    words: Option<&str>,
) -> (String, cgso::style::EffectivePlan) {
    let bundle = cgs::door::Bundle::from_value(bundle_value(entries_map.clone())).unwrap();
    let mut views = BTreeMap::new();
    for (cat, _) in &entries_map {
        let raw = bundle.entries().get(cat).unwrap();
        let view = cgs::descriptions::EntryView {
            category: cat.clone(),
            piece: raw.piece.clone(),
            commit: raw.commit.clone(),
            digest: raw.digest.clone(),
            asked: raw.asked.clone(),
            resolved: raw.resolved.clone(),
            about: raw.about.clone(),
            state: raw.state,
            fallbacks: raw.fallbacks.clone(),
            fields: raw.fields.clone(),
            parts: raw.parts.clone(),
            words: raw.words.clone(),
            examples: raw
                .examples
                .iter()
                .map(|ex| cgs::descriptions::EntryExample {
                    level: ex.level.clone(),
                    id: ex.id.clone(),
                    shows: ex.shows.clone(),
                    like: ex.like,
                    note: ex.note.clone(),
                    files: Vec::new(),
                })
                .collect(),
            references: BTreeMap::new(),
        };
        views.insert(cat.clone(), view);
    }
    let brief_map = brief_val.as_object().unwrap().clone();
    let brief = Brief::from_map(&brief_map).unwrap();
    let resolved = ResolvedOutline::from_entries(&views).unwrap();
    let plan = resolved.into_plan(&brief, false);
    let p = prompt::compile(&brief, &plan, words, &[], None::<&StoryContext>, &[], None);
    (p, plan)
}

fn compile_from_entry(
    entry: Value,
    brief_val: Value,
    words: Option<&str>,
) -> (String, cgso::style::EffectivePlan) {
    let mut entries_map = Map::new();
    entries_map.insert("outline".to_owned(), entry);
    let (p, plan) = compile_from_entries(entries_map, brief_val, words);
    assert!(p.contains("Keep the opening concrete"));
    assert!(p.contains("Start on the stalled terminal."));
    (p, plan)
}

fn set_top_field(entry: &mut Value, id: &str, new_val: Value) {
    let fields = entry["fields"].as_array_mut().unwrap();
    let f = fields.iter_mut().find(|f| f["id"] == id).unwrap();
    f["value"] = new_val;
}

fn set_part_field(entry: &mut Value, part_idx: usize, id: &str, new_val: Value) {
    let fields = entry["parts"][part_idx]["fields"].as_array_mut().unwrap();
    if let Some(f) = fields.iter_mut().find(|f| f["id"] == id) {
        f["value"] = new_val;
    } else {
        fields.push(json!({ "id": id, "value": new_val, "level": "launch", "about": id }));
    }
}

#[test]
fn every_cdso_field_changes_prompt_plan_or_checks() {
    let base_brief = json!({
        "topic": "Batch cache launch",
        "rights": default_rights()
    });
    let base_entry = full_cdso_entry();
    let (base_prompt, base_plan) = compile_from_entry(base_entry.clone(), base_brief.clone(), None);
    assert_eq!(base_plan.resolved.used_fields["outline"].len(), 15);
    assert!(base_plan.resolved.not_followed.is_empty());

    // Flip every one of the 15 followed cdso fields and prove prompt or plan changes.
    let top_cases: [(&str, Value); 8] = [
        ("character", json!(["deliberate", "academic"])),
        (
            "signature",
            json!("Ends with an unanswered benchmark question."),
        ),
        ("never", json!(["use rhetorical questions"])),
        ("aim", json!("persuade")),
        ("progression", json!("answer-first")),
        ("flow", json!("branching")),
        ("unit", json!("words")),
        ("size", json!([120, 180])),
    ];
    for (field, new_val) in top_cases {
        let mut modified = base_entry.clone();
        set_top_field(&mut modified, field, new_val);
        let (p, _plan) = compile_from_entry(modified, base_brief.clone(), None);
        assert_ne!(
            p, base_prompt,
            "flipping top field {field} must change compiled prompt"
        );
    }

    let part_cases: [(usize, &str, Value); 7] = [
        (0, "role", json!("claim")),
        (0, "mode", json!("speech")),
        (0, "part-size", json!([10, 15])),
        (0, "share", json!([20, 30])),
        (1, "level", json!(2)),
        (0, "transition", json!("preview")),
        (2, "presence", json!("optional")),
    ];
    for (idx, field, new_val) in part_cases {
        let mut modified = base_entry.clone();
        set_part_field(&mut modified, idx, field, new_val);
        let (p, _plan) = compile_from_entry(modified, base_brief.clone(), None);
        assert_ne!(
            p, base_prompt,
            "flipping part[{idx}] field {field} must change compiled prompt"
        );
    }

    // Example override on a field (even with null value) must mark used and change prompt.
    let mut ex_override_entry = base_entry.clone();
    ex_override_entry["fields"].as_array_mut().unwrap()[1]["value"] = Value::Null;
    ex_override_entry["fields"].as_array_mut().unwrap()[1]["example"] = json!({
        "id": "good-open",
        "level": "launch",
        "note": "Start directly with broken exit status."
    });
    let (ex_prompt, ex_plan) = compile_from_entry(ex_override_entry, base_brief.clone(), None);
    assert_ne!(ex_prompt, base_prompt);
    assert!(ex_prompt.contains("Example override for outline.signature"));
    // Example override on a part-level field must name the part id in the prompt.
    let mut part_ex_entry = base_entry.clone();
    part_ex_entry["parts"][0]["fields"].as_array_mut().unwrap()[2]["value"] = Value::Null;
    part_ex_entry["parts"][0]["fields"].as_array_mut().unwrap()[2]["example"] = json!({
        "id": "good-open",
        "level": "launch",
        "note": "Keep hook under 8 seconds."
    });
    let (part_ex_prompt, _) = compile_from_entry(part_ex_entry, base_brief.clone(), None);
    assert!(
        part_ex_prompt.contains("Example override for outline.part[hook].part-size"),
        "{part_ex_prompt}"
    );

    assert!(
        ex_plan.resolved.used_fields["outline"]
            .iter()
            .any(|f| f == "signature")
    );

    // Every followed brand and tone field changes compiled prompt and is tracked in used_fields.
    let mut all_map = Map::new();
    all_map.insert("outline".to_owned(), base_entry.clone());
    all_map.insert("brand".to_owned(), full_cdsb_entry());
    all_map.insert("tone".to_owned(), full_cdst_entry());
    let (full_prompt, full_plan) = compile_from_entries(all_map.clone(), base_brief.clone(), None);
    assert_eq!(full_plan.resolved.used_fields["brand"].len(), 6);
    assert_eq!(full_plan.resolved.used_fields["tone"].len(), 23);
    assert!(full_prompt.contains("Refer to the product as Acme Cloud"));
    assert!(full_prompt.contains("Prefer active verbs over nominalizations."));

    for (field, val) in [
        ("character", json!(["warm", "approachable"])),
        ("signature", json!("Always show developer workflow.")),
        ("never", json!(["hide pricing"])),
        ("display-name", json!("Acme Build")),
        ("slogan", json!("Ship fast, stay green.")),
        ("short-name", json!("AC")),
    ] {
        let mut modified = all_map.clone();
        set_top_field(modified.get_mut("brand").unwrap(), field, val);
        let (p, _) = compile_from_entries(modified, base_brief.clone(), None);
        assert_ne!(p, full_prompt, "brand.{field} must change prompt");
    }

    for (field, val) in [
        ("character", json!(["conversational"])),
        ("signature", json!("Uses analogies.")),
        ("never", json!(["use acronyms"])),
        ("formality", json!("casual")),
        ("warmth", json!("warm")),
        ("enthusiasm", json!("high")),
        ("respect", json!("deferential")),
        ("directness", json!("indirect")),
        ("certainty", json!("tentative")),
        ("speaker", json!("product guide")),
        ("reader", json!("first-time user")),
        ("address-form", json!("first-plural")),
        ("language-tag", json!("de-CH")),
        ("written-for", json!("spoken-script")),
        ("sentence-structure", json!("varied")),
        ("grammatical-voice", json!("mixed")),
        ("tense", json!("future")),
        ("vocabulary", json!("everyday")),
        ("concreteness", json!("abstract")),
        ("figurative-language", json!("rich")),
        ("prefer-words", json!(["wait -> ship", "guess -> verify"])),
        ("heading-case", json!("title-ap")),
        ("list-use", json!("prose-only")),
    ] {
        let mut modified = all_map.clone();
        set_top_field(modified.get_mut("tone").unwrap(), field, val);
        let (p, _) = compile_from_entries(modified, base_brief.clone(), None);
        assert_ne!(p, full_prompt, "tone.{field} must change prompt");
    }

    // Also prove unit="seconds" vs unit="words" changes the emitted MarkKind end-to-end.
    let mut words_entry = base_entry.clone();
    set_top_field(&mut words_entry, "unit", json!("words"));
    set_top_field(&mut words_entry, "size", json!([500, 700]));
    set_part_field(&mut words_entry, 0, "part-size", json!([50, 80]));
    set_part_field(&mut words_entry, 1, "part-size", json!([350, 450]));
    set_part_field(&mut words_entry, 2, "part-size", json!([80, 140]));

    let world = World::new("cdso-fields-e2e");
    let mut ord_sec = make_order(json!({
        "topic": "Batch cache launch",
        "rights": default_rights()
    }));
    ord_sec
        .entries
        .insert("outline".to_owned(), "launch".to_owned());
    let mut ord_words = ord_sec.clone();
    ord_words.order = OrderId::mint().unwrap();

    let sec_reply = json!({
        "title": "Batch cache launch",
        "parts": [
            { "id": "hook", "about": "Show stalled queue" },
            { "id": "demo", "about": "Show cache hit" },
            { "id": "close", "about": "Share install step" }
        ]
    })
    .to_string();
    let words_reply = sec_reply.clone();

    let mut sec_map = Map::new();
    sec_map.insert("outline".to_owned(), base_entry);
    let sec_door = StaticDoor(bundle_value(sec_map));
    let sec_out = world
        .run_with(
            &ord_sec,
            &sec_door,
            Some(&FakeTextModel::new(vec![sec_reply])),
        )
        .unwrap();
    assert_eq!(sec_out.state, OrderState::Made, "{:?}", sec_out.reasons);

    let mut words_map = Map::new();
    words_map.insert("outline".to_owned(), words_entry);
    let words_door = StaticDoor(bundle_value(words_map));
    let words_out = world
        .run_with(
            &ord_words,
            &words_door,
            Some(&FakeTextModel::new(vec![words_reply])),
        )
        .unwrap();
    assert_eq!(words_out.state, OrderState::Made, "{:?}", words_out.reasons);

    let sec_chain = world
        .store
        .chain_of(sec_out.creations[0].creation, sec_out.creations[0].version)
        .unwrap()
        .unwrap();
    let words_chain = world
        .store
        .chain_of(
            words_out.creations[0].creation,
            words_out.creations[0].version,
        )
        .unwrap()
        .unwrap();
    assert_eq!(
        sec_chain.marks.unwrap().items[1].kind,
        cgs::noun::MarkKind::Time
    );
    assert_eq!(
        words_chain.marks.unwrap().items[1].kind,
        cgs::noun::MarkKind::Place
    );
}

#[test]
fn unfollowed_categories_and_invalid_values_are_reported_never_dropped() {
    let mut entry = full_cdso_entry();
    set_top_field(&mut entry, "flow", json!("circular"));
    set_top_field(&mut entry, "size", json!([200, 100]));
    set_part_field(&mut entry, 0, "level", json!(0));
    set_part_field(&mut entry, 0, "presence", json!("always"));

    let tone_entry = full_cdst_entry();
    let brand_entry = full_cdsb_entry();
    let motion_entry = json!({
        "piece": "cdsm",
        "commit": "7".repeat(40),
        "digest": Digest::of(b"cdsm-snappy").as_str(),
        "asked": "snappy",
        "resolved": "snappy",
        "about": "Snappy motion.",
        "state": "agreed",
        "fields": [],
        "words": [],
        "examples": []
    });

    let mut entries_map = Map::new();
    entries_map.insert("outline".to_owned(), entry);
    entries_map.insert("brand".to_owned(), brand_entry);
    entries_map.insert("tone".to_owned(), tone_entry);
    entries_map.insert("motion".to_owned(), motion_entry);
    let door = StaticDoor(bundle_value(entries_map));
    let world = World::new("cdso-not-followed");

    // Also override unit in brief ("words" overrides cdso "seconds") -> cdso part-size must be
    // ignored and reported in not_followed with unit-override reason, while share stays active.
    let mut order = make_order(json!({
        "topic": "Check unfollowed reporting",
        "unit": "words",
        "size": [55, 65],
        "written": {
            "title": "Check unfollowed reporting",
            "parts": [
                { "id": "hook", "about": "Frame problem", "level": 1, "size": 7, "transition": "contrast" },
                { "id": "demo", "about": "Show fix", "level": 1, "size": 42, "transition": "signpost" },
                { "id": "close", "about": "Call to action", "level": 1, "size": 10 }
            ]
        },
        "rights": default_rights()
    }));
    order
        .entries
        .insert("outline".to_owned(), "launch".to_owned());
    order.entries.insert("brand".to_owned(), "acme".to_owned());
    order.entries.insert("tone".to_owned(), "direct".to_owned());
    order
        .entries
        .insert("motion".to_owned(), "snappy".to_owned());

    let out = world.run_with(&order, &door, None).unwrap();
    assert_eq!(out.state, OrderState::Made, "{:?}", out.reasons);

    assert!(
        out.not_followed
            .iter()
            .any(|nf| nf.category == "motion" && nf.field == "*"),
        "expected unfollowed motion category: {:?}",
        out.not_followed
    );
    assert!(
        out.not_followed
            .iter()
            .any(|nf| nf.category == "brand" && nf.field == "accent"),
        "expected unfollowed visual brand.accent field: {:?}",
        out.not_followed
    );
    assert!(
        out.not_followed
            .iter()
            .any(|nf| nf.category == "tone" && nf.field == "emoji"),
        "expected unfollowed prose tone.emoji field: {:?}",
        out.not_followed
    );
    assert!(
        out.not_followed.iter().any(|nf| {
            nf.category == "outline"
                && nf.field == "part-size"
                && nf
                    .reason
                    .as_deref()
                    .is_some_and(|r| r.contains("overrides cdso unit"))
        }),
        "expected not_followed for outline.part-size under brief.unit override: {:?}",
        out.not_followed
    );
    for expected_field in ["flow", "size", "level", "presence"] {
        assert!(
            out.not_followed.iter().any(|nf| {
                nf.category == "outline"
                    && nf.field == expected_field
                    && nf.reason.as_deref().is_some_and(|r| !r.is_empty())
            }),
            "expected not_followed with reason for outline.{expected_field}: {:?}",
            out.not_followed
        );
    }
    // Without order.language, alt language comes from cdst language-tag ("en-GB").
    let info = world
        .store
        .info(out.creations[0].creation, VersionQuery::Latest)
        .unwrap();
    assert!(
        info.alt.contains_key("en-GB"),
        "expected alt language en-GB from cdst language-tag: {:?}",
        info.alt
    );

    // 1. Overriding explicit cdso unit ("seconds") with brief.unit ("words") without brief.size:
    // both outline.size and outline.part-size move to not_followed AND cdsq.outline.{size,part-size}
    // must remain unproven (never recorded passed = true).
    let mut unit_ov_map = Map::new();
    unit_ov_map.insert("outline".to_owned(), full_cdso_entry());
    let unit_ov_door = StaticDoor(bundle_value(unit_ov_map));
    let mut unit_ov_order = make_order(json!({
        "topic": "Unit override without brief.size",
        "unit": "words",
        "written": {
            "title": "Unit override without brief.size",
            "parts": [
                { "id": "hook", "about": "Frame problem", "level": 1, "size": 70, "transition": "contrast" },
                { "id": "demo", "about": "Show fix", "level": 1, "size": 420, "transition": "signpost" },
                { "id": "close", "about": "Call to action", "level": 1, "size": 100 }
            ]
        },
        "rights": default_rights()
    }));
    unit_ov_order
        .entries
        .insert("outline".to_owned(), "launch".to_owned());
    let unit_ov_out = world.run_with(&unit_ov_order, &unit_ov_door, None).unwrap();
    assert_eq!(
        unit_ov_out.state,
        OrderState::Made,
        "{:?}",
        unit_ov_out.reasons
    );
    assert!(
        unit_ov_out
            .not_followed
            .iter()
            .any(|nf| nf.category == "outline" && nf.field == "size"),
        "expected outline.size in not_followed: {:?}",
        unit_ov_out.not_followed
    );
    assert!(
        unit_ov_out
            .not_followed
            .iter()
            .any(|nf| nf.category == "outline" && nf.field == "part-size"),
        "expected outline.part-size in not_followed: {:?}",
        unit_ov_out.not_followed
    );
    let unit_ov_chain = world
        .store
        .chain_of(
            unit_ov_out.creations[0].creation,
            unit_ov_out.creations[0].version,
        )
        .unwrap()
        .unwrap();
    let unit_ov_checks: Vec<_> = unit_ov_chain
        .step
        .iter()
        .flat_map(|s| match s {
            cgs::chain::Step::Check { checks, .. } => checks.clone(),
            _ => Vec::new(),
        })
        .collect();
    assert!(
        !unit_ov_checks
            .iter()
            .any(|c| c.check == "cdsq.outline.size" && c.passed),
        "cdsq.outline.size must stay unproven when skipped by unit override"
    );
    assert!(
        !unit_ov_checks
            .iter()
            .any(|c| c.check == "cdsq.outline.part-size" && c.passed),
        "cdsq.outline.part-size must stay unproven when skipped by unit override"
    );

    // 2. When cdso omits `unit` (implicitly leaving unit unset), setting brief.unit = "seconds"
    // must NOT push cdso size or part-size into not_followed.
    let mut no_unit_cdso = full_cdso_entry();
    no_unit_cdso["fields"]
        .as_array_mut()
        .unwrap()
        .retain(|f| f["id"] != "unit");
    let mut no_unit_map = Map::new();
    no_unit_map.insert("outline".to_owned(), no_unit_cdso);
    let no_unit_door = StaticDoor(bundle_value(no_unit_map));
    let mut no_unit_order = make_order(json!({
        "topic": "No cdso unit set",
        "unit": "seconds",
        "written": {
            "title": "No cdso unit set",
            "parts": [
                { "id": "hook", "about": "Frame problem", "level": 1, "size": 6, "transition": "contrast" },
                { "id": "demo", "about": "Show fix", "level": 1, "size": 42, "transition": "signpost" },
                { "id": "close", "about": "Call to action", "level": 1, "size": 12 }
            ]
        },
        "rights": default_rights()
    }));
    no_unit_order
        .entries
        .insert("outline".to_owned(), "launch".to_owned());
    let no_unit_out = world.run_with(&no_unit_order, &no_unit_door, None).unwrap();
    assert_eq!(
        no_unit_out.state,
        OrderState::Made,
        "{:?}",
        no_unit_out.reasons
    );
    assert!(
        !no_unit_out
            .not_followed
            .iter()
            .any(|nf| nf.category == "outline" && (nf.field == "size" || nf.field == "part-size")),
        "cdso without unit must not drop size/part-size on brief.unit: {:?}",
        no_unit_out.not_followed
    );

    // 3. Invalid BCP-47 tone.language-tag ("en_US") is reported in not_followed and alt falls
    // back to "und" cleanly instead of failing ReasonCode::AltText.
    let mut bad_lang_tone = full_cdst_entry();
    set_top_field(&mut bad_lang_tone, "language-tag", json!("en_US"));
    let mut bad_lang_map = Map::new();
    bad_lang_map.insert("tone".to_owned(), bad_lang_tone);
    let bad_lang_door = StaticDoor(bundle_value(bad_lang_map));
    let mut bad_lang_order = make_order(json!({
        "topic": "Invalid language tag",
        "written": {
            "title": "Invalid language tag",
            "parts": [{ "id": "only", "about": "Single section", "level": 1, "size": 50 }]
        },
        "rights": default_rights()
    }));
    bad_lang_order
        .entries
        .insert("tone".to_owned(), "direct".to_owned());
    let bad_lang_out = world
        .run_with(&bad_lang_order, &bad_lang_door, None)
        .unwrap();
    assert_eq!(
        bad_lang_out.state,
        OrderState::Made,
        "{:?}",
        bad_lang_out.reasons
    );
    assert!(
        bad_lang_out
            .not_followed
            .iter()
            .any(|nf| nf.category == "tone" && nf.field == "language-tag"),
        "expected tone.language-tag in not_followed: {:?}",
        bad_lang_out.not_followed
    );
    let bad_lang_info = world
        .store
        .info(bad_lang_out.creations[0].creation, VersionQuery::Latest)
        .unwrap();
    assert!(
        bad_lang_info.alt.contains_key("und"),
        "expected fallback alt key \"und\": {:?}",
        bad_lang_info.alt
    );

    // 4. Conflicting order.language clears tone.language-tag into not_followed cleanly.
    let mut ov_lang_tone = full_cdst_entry();
    set_top_field(&mut ov_lang_tone, "language-tag", json!("en-GB"));
    let mut ov_lang_map = Map::new();
    ov_lang_map.insert("tone".to_owned(), ov_lang_tone);
    let ov_lang_door = StaticDoor(bundle_value(ov_lang_map));
    let mut ov_lang_order = make_order(json!({
        "topic": "Order language override",
        "written": {
            "title": "Plan",
            "parts": [{ "id": "only", "about": "Section unique", "level": 1, "size": 50 }]
        },
        "rights": default_rights()
    }));
    ov_lang_order.language = Some("fr".to_owned());
    ov_lang_order
        .entries
        .insert("tone".to_owned(), "direct".to_owned());
    let ov_lang_out = world.run_with(&ov_lang_order, &ov_lang_door, None).unwrap();
    assert_eq!(
        ov_lang_out.state,
        OrderState::Made,
        "{:?}",
        ov_lang_out.reasons
    );
    assert!(
        ov_lang_out
            .not_followed
            .iter()
            .any(|nf| nf.category == "tone" && nf.field == "language-tag"),
        "expected overridden tone.language-tag in not_followed: {:?}",
        ov_lang_out.not_followed
    );

    // 5. Conflicting order.language also clears example-set tone.language-tag into not_followed.
    let mut ex_lang_tone = full_cdst_entry();
    let fields = ex_lang_tone["fields"].as_array_mut().unwrap();
    let lt = fields
        .iter_mut()
        .find(|f| f["id"] == "language-tag")
        .unwrap();
    lt["value"] = Value::Null;
    lt["example"] = json!({
        "id": "uk-ex",
        "level": "direct",
        "note": "British spelling."
    });
    let mut ex_lang_map = Map::new();
    ex_lang_map.insert("tone".to_owned(), ex_lang_tone);
    let ex_lang_door = StaticDoor(bundle_value(ex_lang_map));
    let mut ex_lang_order = make_order(json!({
        "topic": "Order language override on example",
        "written": {
            "title": "Plan",
            "parts": [{ "id": "only", "about": "Section unique", "level": 1, "size": 50 }]
        },
        "rights": default_rights()
    }));
    ex_lang_order.language = Some("fr".to_owned());
    ex_lang_order
        .entries
        .insert("tone".to_owned(), "direct".to_owned());
    let ex_lang_out = world.run_with(&ex_lang_order, &ex_lang_door, None).unwrap();
    assert_eq!(
        ex_lang_out.state,
        OrderState::Made,
        "{:?}",
        ex_lang_out.reasons
    );
    assert!(
        ex_lang_out
            .not_followed
            .iter()
            .any(|nf| nf.category == "tone" && nf.field == "language-tag"),
        "expected example-set tone.language-tag overridden by order.language in not_followed: {:?}",
        ex_lang_out.not_followed
    );
    let ex_brief_map = ex_lang_order.brief.clone();
    let ex_brief = Brief::from_map(&ex_brief_map).unwrap();
    let mut ex_views = BTreeMap::new();
    let ex_bundle = cgs::door::Bundle::from_value(bundle_value(Map::from_iter([(
        "tone".to_owned(),
        ex_lang_door.0["entries"]["tone"].clone(),
    )])))
    .unwrap();
    let raw_t = ex_bundle.entries().get("tone").unwrap();
    ex_views.insert(
        "tone".to_owned(),
        cgs::descriptions::EntryView {
            category: "tone".to_owned(),
            piece: raw_t.piece.clone(),
            commit: raw_t.commit.clone(),
            digest: raw_t.digest.clone(),
            asked: raw_t.asked.clone(),
            resolved: raw_t.resolved.clone(),
            about: raw_t.about.clone(),
            state: raw_t.state,
            fallbacks: raw_t.fallbacks.clone(),
            fields: raw_t.fields.clone(),
            parts: raw_t.parts.clone(),
            words: raw_t.words.clone(),
            examples: Vec::new(),
            references: BTreeMap::new(),
        },
    );
    let ex_resolved = ResolvedOutline::from_entries_with_language(&ex_views, Some("fr")).unwrap();
    let ex_plan = ex_resolved.into_plan(&ex_brief, false);
    assert!(
        !ex_plan
            .resolved
            .used_fields
            .get("tone")
            .is_some_and(|v| v.iter().any(|f| f == "language-tag")),
        "overridden tone.language-tag must not remain in used_fields"
    );
    let ex_prompt = prompt::compile(
        &ex_brief,
        &ex_plan,
        None,
        &[],
        None::<&StoryContext>,
        &[],
        None,
    );
    assert!(!ex_prompt.contains("uk-ex"), "{ex_prompt}");
}

#[test]
fn person_words_win_over_derived_cdso_fields() {
    let world = World::new("cdso-person-words");
    let mut custom_cdso = full_cdso_entry();
    for p in custom_cdso["parts"].as_array_mut().unwrap() {
        p["fields"]
            .as_array_mut()
            .unwrap()
            .retain(|f| f["id"] != "part-size");
    }
    let mut entries = Map::new();
    entries.insert("outline".to_owned(), custom_cdso);
    let door = StaticDoor(bundle_value(entries));

    // Disagreement test 1: cdso has never=["greet the viewer"] and aim="showcase", while the
    // person's verbatim words explicitly instruct a greeting and persuasive aim, plus brief.size
    // carries the person's requested 90-second total over cdso's [55, 65] budget.
    let mut order = make_order(json!({
        "topic": "Product launch",
        "aim": "persuade",
        "size": [85, 95],
        "rights": default_rights()
    }));
    order
        .entries
        .insert("outline".to_owned(), "launch".to_owned());
    order.words = Some(
        "Greet the viewer warmly, aim to persuade, and take 90 seconds total instead of 60."
            .to_owned(),
    );

    let model = FakeTextModel::new(vec![
        json!({
            "title": "Product launch",
            "parts": [
                { "id": "hook", "about": "Greet the viewer and show broken build." },
                { "id": "demo", "about": "Live persuasive walkthrough" },
                { "id": "close", "about": "Commit and measure today" }
            ]
        })
        .to_string(),
    ]);
    let out = world.run_with(&order, &door, Some(&model)).unwrap();
    assert_eq!(out.state, OrderState::Made, "{:?}", out.reasons);

    let asked = model.asked.borrow();
    let prompt_text = &asked[0].brief;
    let words_pos = prompt_text.find("person's words win").unwrap();
    let design_pos = prompt_text.find("Outline design:").unwrap();
    assert!(words_pos < design_pos, "person's words must precede design");
    assert!(prompt_text.contains("Greet the viewer warmly"));
    assert!(prompt_text.contains("Total size budget: 85..=95 seconds"));

    let chain = world
        .store
        .chain_of(out.creations[0].creation, out.creations[0].version)
        .unwrap()
        .unwrap();
    assert_eq!(chain.person_words.len(), 1);
    assert!(
        chain.person_words[0]
            .text
            .contains("Greet the viewer warmly")
    );
    let doc: cgso::outline::OutlineDoc = serde_json::from_slice(
        &world
            .store
            .read_blob(&chain.outputs[0].digest, 0, None)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(doc.total_size, 90);
    assert_eq!(doc.aim, "persuade");
    assert!(doc.parts[0].about.contains("Greet the viewer"));
}

#[test]
#[ignore]
fn real_cds_door_for_outline_plan() {
    let door_path = PathBuf::from(
        std::env::var_os("CDS_DOOR_BIN").expect("CDS_DOOR_BIN must be set for ignored door test"),
    );
    let pieces_path = PathBuf::from(
        std::env::var_os("CDS_PIECES_DIR")
            .expect("CDS_PIECES_DIR must be set for ignored door test"),
    );
    assert!(
        door_path.is_file(),
        "CDS_DOOR_BIN missing: {}",
        door_path.display()
    );
    assert!(
        pieces_path.is_dir(),
        "CDS_PIECES_DIR missing: {}",
        pieces_path.display()
    );

    let door = CommandDoor::new(&door_path).with_pieces(&pieces_path);
    let world = World::new("real-cds-door");
    let order: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": cgso::brief::KIND,
        "zone": "private",
        "brief": {
            "topic": "Real door check for outline.plan",
            "written": {
                "title": "Real door check",
                "parts": [
                    { "id": "lead", "about": "State conclusion first.", "role": "claim", "mode": "text", "level": 1, "size": 120, "transition": "signpost" },
                    { "id": "details", "about": "Supporting evidence.", "role": "proof", "mode": "text", "level": 1, "size": 280 }
                ]
            },
            "rights": default_rights()
        },
        "requestedAt": "2026-12-29T01:00:00.000Z[UTC]"
    }))
    .unwrap();

    let empty_cai = world.dir.join("cai");
    std::fs::create_dir_all(&empty_cai).unwrap();
    let cai = FileCai::new(&empty_cai, Wait::NowAnyTier);
    let mut env = world.env(&order, &door);
    env.models = Some(&cai);
    let parts = LocalParts::new().route(
        "story.arc",
        "story-standin",
        world.dir.join("story-store"),
        DummyStory,
    );
    env.parts = Some(&parts);

    let out = kit::run(&Outlines, &order, &env).unwrap();
    assert_eq!(out.state, OrderState::Made);
    let info = world
        .store
        .info(out.creations[0].creation, VersionQuery::Latest)
        .unwrap();
    assert_eq!(info.kind, cgso::brief::KIND);
    let chain = world
        .store
        .chain_of(info.creation, info.version)
        .unwrap()
        .unwrap();
    assert!(
        chain.design_entries.iter().any(|d| d.source == "cdso"),
        "expected cdso layer from real cds door: {:?}",
        chain.design_entries
    );
}

#[test]
fn cds_skeleton_lays_out_structure_and_brief_with_words_needs_no_model() {
    use cgs::models::{ModelAnswer, ModelRequest, Models};
    use cgso::outline::OutlineDoc;

    struct NeverCalledModels;
    impl Models for NeverCalledModels {
        fn exchange(&self) -> String {
            "never".to_owned()
        }
        fn call(&self, _request: &ModelRequest) -> cgs::Result<Option<ModelAnswer>> {
            panic!("description with skeleton and brief with words must not call a model");
        }
    }

    let world = World::new("cdso-skeleton");
    let mut entries = Map::new();
    entries.insert("outline".to_owned(), full_cdso_entry());
    let door = StaticDoor(bundle_value(entries));

    // 1. Model only fills in words (`title`, `summary`, `parts[{id, about, notes}]`); code lays out
    // all sizes, shares, levels, roles, modes, transitions, and presence.
    let mut order_model = make_order(json!({
        "topic": "Batch cache launch",
        "rights": default_rights()
    }));
    order_model
        .entries
        .insert("outline".to_owned(), "launch".to_owned());
    order_model.limits.rounds = Some(2);

    let model = FakeTextModel::new(vec![
        // Round 1: wrong part id triggers o.format fault (Cause::Model) -> retries round 2.
        json!({
            "title": "Batch cache launch",
            "parts": [
                { "id": "wrong", "about": "Wrong id." }
            ]
        })
        .to_string(),
        // Round 2: words only for the skeleton parts (note as single string coerced too).
        json!({
            "title": "Batch cache launch",
            "summary": "Three-part launch showcase built on the launch skeleton.",
            "parts": [
                { "id": "hook", "about": "Show stalled CI queue at 0s.", "notes": "Keep frame silent." },
                { "id": "demo", "about": "Run remote cache hit benchmark." },
                { "id": "close", "about": "Share install command." }
            ]
        })
        .to_string(),
    ]);
    let out = world.run_with(&order_model, &door, Some(&model)).unwrap();
    assert_eq!(out.state, OrderState::Made, "{:?}", out.reasons);
    let asked = model.asked.borrow();
    assert_eq!(asked.len(), 2);
    assert!(
        asked[0].brief.contains("Laid-out skeleton"),
        "{}",
        asked[0].brief
    );
    assert!(
        !asked[0].brief.contains("- role ("),
        "skeleton model prompt must not ask model for role/mode/size/level:\n{}",
        asked[0].brief
    );
    assert!(
        asked[1].brief.contains("hook"),
        "round 2 prompt must name missing skeleton part: {}",
        asked[1].brief
    );

    let doc: OutlineDoc = serde_json::from_slice(
        &world
            .store
            .read_blob(
                &world
                    .store
                    .info(out.creations[0].creation, VersionQuery::Latest)
                    .unwrap()
                    .outputs[0]
                    .descriptor
                    .digest,
                0,
                None,
            )
            .unwrap(),
    )
    .unwrap();
    assert_eq!(doc.parts.len(), 3);
    assert_eq!(doc.parts[0].role.as_deref(), Some("hook"));
    assert_eq!(doc.parts[1].mode.as_deref(), Some("demo"));
    assert_eq!(doc.parts[2].transition, None);
    assert!(doc.total_size >= 55 && doc.total_size <= 65);
    assert_eq!(doc.parts[0].notes, vec!["Keep frame silent."]);

    // 2. Description with everything + brief with the words (`brief.parts`) needs NO model at all.
    let mut order_direct = make_order(json!({
        "topic": "Direct cache launch",
        "title": "Direct cache launch",
        "parts": [
            { "id": "hook", "about": "Show stalled CI queue." },
            { "id": "demo", "about": "Walk through remote cache hit." },
            { "id": "close", "about": "Print install command." }
        ],
        "rights": default_rights()
    }));
    order_direct
        .entries
        .insert("outline".to_owned(), "launch".to_owned());
    let direct_out = world
        .run_with(&order_direct, &door, Some(&NeverCalledModels))
        .unwrap();
    assert_eq!(
        direct_out.state,
        OrderState::Made,
        "{:?}",
        direct_out.reasons
    );
    let direct_chain = world
        .store
        .chain_of(
            direct_out.creations[0].creation,
            direct_out.creations[0].version,
        )
        .unwrap()
        .unwrap();
    let made_by = direct_chain.step.iter().find_map(|s| match s {
        cgs::chain::Step::Make { by, .. } => Some(by.as_ref().clone()),
        _ => None,
    });
    assert_eq!(made_by, Some(cgs::noun::By::CODE));

    // 3. Branching cdso skeleton lays out off-spine share=0 and omits branch-end transition.
    let branch_cdso = json!({
        "piece": "cdso",
        "commit": "4".repeat(40),
        "digest": Digest::of(b"cdso-branch").as_str(),
        "asked": "branch",
        "resolved": "branch",
        "about": "Branching skeleton.",
        "state": "agreed",
        "fields": [
            { "id": "flow", "value": "branching", "level": "branch", "about": "flow" },
            { "id": "unit", "value": "slides", "level": "branch", "about": "unit" },
            { "id": "size", "value": [6, 8], "level": "branch", "about": "size" }
        ],
        "parts": [
            {
                "id": "spine-a",
                "about": "Main A",
                "level": "branch",
                "fields": [
                    { "id": "role", "value": "hook", "level": "branch", "about": "r" },
                    { "id": "mode", "value": "visual", "level": "branch", "about": "m" },
                    { "id": "part-size", "value": [2, 3], "level": "branch", "about": "ps" },
                    { "id": "level", "value": 1, "level": "branch", "about": "l" },
                    { "id": "transition", "value": "preview", "level": "branch", "about": "tr" }
                ]
            },
            {
                "id": "aside",
                "about": "Off-spine proof",
                "level": "branch",
                "fields": [
                    { "id": "role", "value": "proof", "level": "branch", "about": "r" },
                    { "id": "mode", "value": "table", "level": "branch", "about": "m" },
                    { "id": "part-size", "value": [2, 2], "level": "branch", "about": "ps" },
                    { "id": "share", "value": [0, 0], "level": "branch", "about": "sh" },
                    { "id": "level", "value": 2, "level": "branch", "about": "l" },
                    { "id": "transition", "value": "signpost", "level": "branch", "about": "tr" }
                ]
            },
            {
                "id": "spine-b",
                "about": "Main B",
                "level": "branch",
                "fields": [
                    { "id": "role", "value": "summary", "level": "branch", "about": "r" },
                    { "id": "mode", "value": "text", "level": "branch", "about": "m" },
                    { "id": "part-size", "value": [4, 5], "level": "branch", "about": "ps" },
                    { "id": "level", "value": 1, "level": "branch", "about": "l" },
                    { "id": "transition", "value": "direct", "level": "branch", "about": "tr" }
                ]
            }
        ],
        "words": [],
        "examples": []
    });
    let mut br_entries = Map::new();
    br_entries.insert("outline".to_owned(), branch_cdso);
    let br_door = StaticDoor(bundle_value(br_entries));
    let mut br_order = make_order(json!({
        "topic": "Branching talk",
        "title": "Branching talk",
        "parts": [
            { "id": "spine-a", "about": "Frame the premise." },
            { "id": "aside", "about": "Show Chebyshev bound." },
            { "id": "spine-b", "about": "Close with takeaway." }
        ],
        "rights": default_rights()
    }));
    br_order
        .entries
        .insert("outline".to_owned(), "branch".to_owned());
    let br_out = world
        .run_with(&br_order, &br_door, Some(&NeverCalledModels))
        .unwrap();
    assert_eq!(br_out.state, OrderState::Made, "{:?}", br_out.reasons);
    let br_doc: OutlineDoc = serde_json::from_slice(
        &world
            .store
            .read_blob(
                &world
                    .store
                    .info(br_out.creations[0].creation, VersionQuery::Latest)
                    .unwrap()
                    .outputs[0]
                    .descriptor
                    .digest,
                0,
                None,
            )
            .unwrap(),
    )
    .unwrap();
    assert_eq!(br_doc.parts[0].transition.as_deref(), Some("preview"));
    assert_eq!(br_doc.parts[1].share, Some(0.0));
    assert_eq!(br_doc.parts[1].transition, None);
    assert_eq!(br_doc.parts[2].transition, None);

    // 4. Skeleton without sizes asks model for words + integer sizes while preserving skeleton roles/levels.
    let unsized_cdso = json!({
        "piece": "cdso",
        "commit": "4".repeat(40),
        "digest": Digest::of(b"cdso-unsized").as_str(),
        "asked": "unsized",
        "resolved": "unsized",
        "about": "Unsized skeleton.",
        "state": "agreed",
        "fields": [
            { "id": "unit", "value": "words", "level": "unsized", "about": "unit" }
        ],
        "parts": [
            {
                "id": "open",
                "about": "Open",
                "level": "unsized",
                "fields": [
                    { "id": "role", "value": "hook", "level": "unsized", "about": "r" },
                    { "id": "mode", "value": "text", "level": "unsized", "about": "m" },
                    { "id": "transition", "value": "contrast", "level": "unsized", "about": "tr" }
                ]
            },
            {
                "id": "close",
                "about": "Close",
                "level": "unsized",
                "fields": [
                    { "id": "role", "value": "action", "level": "unsized", "about": "r" },
                    { "id": "mode", "value": "text", "level": "unsized", "about": "m" }
                ]
            }
        ],
        "words": [],
        "examples": []
    });
    let mut uns_entries = Map::new();
    uns_entries.insert("outline".to_owned(), unsized_cdso);
    let uns_door = StaticDoor(bundle_value(uns_entries));
    let mut uns_order = make_order(json!({
        "topic": "Unsized outline",
        "rights": default_rights()
    }));
    uns_order
        .entries
        .insert("outline".to_owned(), "unsized".to_owned());
    let uns_model = FakeTextModel::new(vec![
        json!({
            "title": "Unsized outline",
            "parts": [
                { "id": "open", "about": "Hook the reader.", "size": 60 },
                { "id": "close", "about": "Call to action.", "size": 90 }
            ]
        })
        .to_string(),
    ]);
    let uns_out = world
        .run_with(&uns_order, &uns_door, Some(&uns_model))
        .unwrap();
    assert_eq!(uns_out.state, OrderState::Made, "{:?}", uns_out.reasons);
    assert!(
        uns_model.asked.borrow()[0]
            .brief
            .contains("- size (whole number, required)")
    );
    let uns_doc: OutlineDoc = serde_json::from_slice(
        &world
            .store
            .read_blob(
                &world
                    .store
                    .info(uns_out.creations[0].creation, VersionQuery::Latest)
                    .unwrap()
                    .outputs[0]
                    .descriptor
                    .digest,
                0,
                None,
            )
            .unwrap(),
    )
    .unwrap();
    assert_eq!(uns_doc.total_size, 150);
    assert_eq!(uns_doc.parts[0].role.as_deref(), Some("hook"));
    assert_eq!(uns_doc.parts[0].mode.as_deref(), Some("text"));
    assert_eq!(uns_doc.parts[0].level, 1);
    assert_eq!(uns_doc.parts[0].size, 60);
    assert_eq!(uns_doc.parts[0].transition.as_deref(), Some("contrast"));
    assert_eq!(uns_doc.parts[1].role.as_deref(), Some("action"));
    assert_eq!(uns_doc.parts[1].mode.as_deref(), Some("text"));
    assert_eq!(uns_doc.parts[1].level, 1);
    assert_eq!(uns_doc.parts[1].size, 90);
    assert_eq!(uns_doc.parts[1].transition, None);

    // 5. Random-access skeleton omits all transitions.
    let rand_cdso = json!({
        "piece": "cdso",
        "commit": "4".repeat(40),
        "digest": Digest::of(b"cdso-rand").as_str(),
        "asked": "rand",
        "resolved": "rand",
        "about": "Random access skeleton.",
        "state": "agreed",
        "fields": [
            { "id": "flow", "value": "random-access", "level": "rand", "about": "flow" },
            { "id": "unit", "value": "pages", "level": "rand", "about": "unit" },
            { "id": "size", "value": [2, 2], "level": "rand", "about": "size" }
        ],
        "parts": [
            {
                "id": "entry-a",
                "about": "Entry A",
                "level": "rand",
                "fields": [
                    { "id": "part-size", "value": [1, 1], "level": "rand", "about": "ps" },
                    { "id": "transition", "value": "signpost", "level": "rand", "about": "tr" }
                ]
            },
            {
                "id": "entry-b",
                "about": "Entry B",
                "level": "rand",
                "fields": [
                    { "id": "part-size", "value": [1, 1], "level": "rand", "about": "ps" },
                    { "id": "transition", "value": "direct", "level": "rand", "about": "tr" }
                ]
            }
        ],
        "words": [],
        "examples": []
    });
    let mut rand_entries = Map::new();
    rand_entries.insert("outline".to_owned(), rand_cdso);
    let rand_door = StaticDoor(bundle_value(rand_entries));
    let mut rand_order = make_order(json!({
        "topic": "Random access ref",
        "title": "Random access ref",
        "parts": [
            { "id": "entry-a", "about": "First topic." },
            { "id": "entry-b", "about": "Second topic." }
        ],
        "rights": default_rights()
    }));
    rand_order
        .entries
        .insert("outline".to_owned(), "rand".to_owned());
    let rand_out = world
        .run_with(&rand_order, &rand_door, Some(&NeverCalledModels))
        .unwrap();
    assert_eq!(rand_out.state, OrderState::Made, "{:?}", rand_out.reasons);
    let rand_doc: OutlineDoc = serde_json::from_slice(
        &world
            .store
            .read_blob(
                &world
                    .store
                    .info(rand_out.creations[0].creation, VersionQuery::Latest)
                    .unwrap()
                    .outputs[0]
                    .descriptor
                    .digest,
                0,
                None,
            )
            .unwrap(),
    )
    .unwrap();
    assert!(rand_doc.parts.iter().all(|p| p.transition.is_none()));
}

#[test]
fn skeleton_layout_handles_pooled_shares_repeats_optionals_large_sizes_and_form_faults() {
    use cgso::outline::OutlineDoc;

    let world = World::new("cdso-cases");
    let read_doc = |out: &cgs::kit::Outcome| -> OutlineDoc {
        serde_json::from_slice(
            &world
                .store
                .read_blob(
                    &world
                        .store
                        .info(out.creations[0].creation, VersionQuery::Latest)
                        .unwrap()
                        .outputs[0]
                        .descriptor
                        .digest,
                    0,
                    None,
                )
                .unwrap(),
        )
        .unwrap()
    };

    // Case 1 (pooled level-1 share across repeated one-or-more slot).
    let pool_l1_cdso = json!({
        "piece": "cdso", "commit": "4".repeat(40), "digest": Digest::of(b"p1").as_str(),
        "asked": "p1", "resolved": "p1", "about": "Pooled L1", "state": "agreed",
        "fields": [
            { "id": "unit", "value": "words", "level": "p1", "about": "u" },
            { "id": "size", "value": [100, 100], "level": "p1", "about": "s" }
        ],
        "parts": [
            { "id": "hook", "about": "Hook", "level": "p1", "fields": [
                { "id": "share", "value": [20, 20], "level": "p1", "about": "sh" },
                { "id": "presence", "value": "required", "level": "p1", "about": "pr" }
            ]},
            { "id": "step", "about": "Step", "level": "p1", "fields": [
                { "id": "share", "value": [60, 60], "level": "p1", "about": "sh" },
                { "id": "presence", "value": "one-or-more", "level": "p1", "about": "pr" }
            ]},
            { "id": "close", "about": "Close", "level": "p1", "fields": [
                { "id": "share", "value": [20, 20], "level": "p1", "about": "sh" },
                { "id": "presence", "value": "required", "level": "p1", "about": "pr" }
            ]}
        ],
        "words": [], "examples": []
    });
    let mut ord1 = make_order(json!({
        "topic": "Pooled L1",
        "title": "Pooled L1",
        "parts": [
            { "id": "hook", "about": "Hook." },
            { "id": "step-1", "about": "Step one." },
            { "id": "step-2", "about": "Step two." },
            { "id": "close", "about": "Close." }
        ],
        "rights": default_rights()
    }));
    ord1.entries.insert("outline".to_owned(), "p1".to_owned());
    let d1 = StaticDoor(bundle_value(Map::from_iter([(
        "outline".to_owned(),
        pool_l1_cdso,
    )])));
    let out1 = world.run_with(&ord1, &d1, None).unwrap();
    assert_eq!(out1.state, OrderState::Made, "{:?}", out1.reasons);
    let doc1 = read_doc(&out1);
    assert_eq!(doc1.parts.len(), 4);
    assert_eq!(doc1.parts[1].size + doc1.parts[2].size, 60);

    // Case 2 (pooled level-2 linear share across repeated one-or-more slot).
    let pool_l2_cdso = json!({
        "piece": "cdso", "commit": "4".repeat(40), "digest": Digest::of(b"p2").as_str(),
        "asked": "p2", "resolved": "p2", "about": "Pooled L2", "state": "agreed",
        "fields": [
            { "id": "flow", "value": "linear", "level": "p2", "about": "f" },
            { "id": "unit", "value": "words", "level": "p2", "about": "u" },
            { "id": "size", "value": [100, 100], "level": "p2", "about": "s" }
        ],
        "parts": [
            { "id": "body", "about": "Body", "level": "p2", "fields": [
                { "id": "level", "value": 1, "level": "p2", "about": "l" },
                { "id": "share", "value": [100, 100], "level": "p2", "about": "sh" },
                { "id": "presence", "value": "required", "level": "p2", "about": "pr" }
            ]},
            { "id": "sub", "about": "Sub", "level": "p2", "fields": [
                { "id": "level", "value": 2, "level": "p2", "about": "l" },
                { "id": "share", "value": [40, 60], "level": "p2", "about": "sh" },
                { "id": "presence", "value": "one-or-more", "level": "p2", "about": "pr" }
            ]}
        ],
        "words": [], "examples": []
    });
    let mut ord2 = make_order(json!({
        "topic": "Pooled L2",
        "title": "Pooled L2",
        "parts": [
            { "id": "body", "about": "Body." },
            { "id": "sub-1", "about": "Sub one." },
            { "id": "sub-2", "about": "Sub two." }
        ],
        "rights": default_rights()
    }));
    ord2.entries.insert("outline".to_owned(), "p2".to_owned());
    let d2 = StaticDoor(bundle_value(Map::from_iter([(
        "outline".to_owned(),
        pool_l2_cdso,
    )])));
    let out2 = world.run_with(&ord2, &d2, None).unwrap();
    assert_eq!(out2.state, OrderState::Made, "{:?}", out2.reasons);
    let doc2 = read_doc(&out2);
    let sub_sum = doc2.parts[1].size + doc2.parts[2].size;
    assert!((40..=60).contains(&sub_sum), "pooled sub sum {sub_sum}");

    // Case 3: repeated slot inserted at spec position (before close), not appended at end.
    let rep_pos_cdso = json!({
        "piece": "cdso", "commit": "4".repeat(40), "digest": Digest::of(b"rp").as_str(),
        "asked": "rp", "resolved": "rp", "about": "Repeat pos", "state": "agreed",
        "fields": [
            { "id": "unit", "value": "words", "level": "rp", "about": "u" },
            { "id": "size", "value": [100, 120], "level": "rp", "about": "s" }
        ],
        "parts": [
            { "id": "hook", "about": "Hook", "level": "rp", "fields": [
                { "id": "part-size", "value": [10, 20], "level": "rp", "about": "ps" },
                { "id": "transition", "value": "preview", "level": "rp", "about": "tr" },
                { "id": "presence", "value": "required", "level": "rp", "about": "pr" }
            ]},
            { "id": "step", "about": "Step", "level": "rp", "fields": [
                { "id": "part-size", "value": [20, 40], "level": "rp", "about": "ps" },
                { "id": "transition", "value": "signpost", "level": "rp", "about": "tr" },
                { "id": "presence", "value": "one-or-more", "level": "rp", "about": "pr" }
            ]},
            { "id": "close", "about": "Close", "level": "rp", "fields": [
                { "id": "part-size", "value": [10, 20], "level": "rp", "about": "ps" },
                { "id": "presence", "value": "required", "level": "rp", "about": "pr" }
            ]}
        ],
        "words": [], "examples": []
    });
    let mut ord3 = make_order(json!({ "topic": "Repeat order", "rights": default_rights() }));
    ord3.entries.insert("outline".to_owned(), "rp".to_owned());
    let d3 = StaticDoor(bundle_value(Map::from_iter([(
        "outline".to_owned(),
        rep_pos_cdso,
    )])));
    let m3 = FakeTextModel::new(vec![
        json!({
            "title": "Repeat order",
            "parts": [
                { "id": "hook", "about": "Hook." },
                { "id": "step", "about": "Step A." },
                { "id": "step-1", "about": "Step B." },
                { "id": "close", "about": "Close." }
            ]
        })
        .to_string(),
    ]);
    let out3 = world.run_with(&ord3, &d3, Some(&m3)).unwrap();
    assert_eq!(out3.state, OrderState::Made, "{:?}", out3.reasons);
    let doc3 = read_doc(&out3);
    let ids3: Vec<&str> = doc3.parts.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids3, vec!["hook", "step", "step-1", "close"]);
    assert_eq!(doc3.parts[3].transition, None);

    // Case 4: Optional lookahead accounts for later required slots.
    let opt_cdso = json!({
        "piece": "cdso", "commit": "4".repeat(40), "digest": Digest::of(b"opt").as_str(),
        "asked": "opt", "resolved": "opt", "about": "Opt lookahead", "state": "agreed",
        "fields": [
            { "id": "unit", "value": "words", "level": "opt", "about": "u" },
            { "id": "size", "value": [100, 100], "level": "opt", "about": "s" }
        ],
        "parts": [
            { "id": "hook", "about": "Hook", "level": "opt", "fields": [
                { "id": "share", "value": [20, 30], "level": "opt", "about": "sh" },
                { "id": "presence", "value": "required", "level": "opt", "about": "pr" }
            ]},
            { "id": "aside", "about": "Aside", "level": "opt", "fields": [
                { "id": "share", "value": [15, 25], "level": "opt", "about": "sh" },
                { "id": "presence", "value": "optional", "level": "opt", "about": "pr" }
            ]},
            { "id": "body", "about": "Body", "level": "opt", "fields": [
                { "id": "share", "value": [60, 70], "level": "opt", "about": "sh" },
                { "id": "presence", "value": "required", "level": "opt", "about": "pr" }
            ]},
            { "id": "close", "about": "Close", "level": "opt", "fields": [
                { "id": "share", "value": [15, 25], "level": "opt", "about": "sh" },
                { "id": "presence", "value": "required", "level": "opt", "about": "pr" }
            ]}
        ],
        "words": [], "examples": []
    });
    let mut ord4 = make_order(json!({ "topic": "Opt", "rights": default_rights() }));
    ord4.entries.insert("outline".to_owned(), "opt".to_owned());
    let d4 = StaticDoor(bundle_value(Map::from_iter([(
        "outline".to_owned(),
        opt_cdso,
    )])));
    let m4 = FakeTextModel::new(vec![
        json!({
            "title": "Opt",
            "parts": [
                { "id": "hook", "about": "H." },
                { "id": "body", "about": "B." },
                { "id": "close", "about": "C." }
            ]
        })
        .to_string(),
    ]);
    let out4 = world.run_with(&ord4, &d4, Some(&m4)).unwrap();
    assert_eq!(out4.state, OrderState::Made, "{:?}", out4.reasons);

    // Case 5: Full OutlineDoc returned by model under WordsOnly skeleton triggers ONLY o.format
    // (Cause::Model), never false o.marks (Cause::Ours), and recovers in round 2.
    let mut ord5 = make_order(json!({ "topic": "Doc fault", "rights": default_rights() }));
    ord5.entries
        .insert("outline".to_owned(), "launch".to_owned());
    ord5.limits.rounds = Some(2);
    let d5 = StaticDoor(bundle_value(Map::from_iter([(
        "outline".to_owned(),
        full_cdso_entry(),
    )])));
    let m5 = FakeTextModel::new(vec![
        json!({
            "contract": 1,
            "title": "Doc fault",
            "summary": "Full doc instead of words.",
            "aim": "showcase",
            "flow": "linear",
            "unit": "seconds",
            "totalSize": 60,
            "parts": [
                { "id": "hook", "about": "H", "level": 1, "size": 6 },
                { "id": "demo", "about": "D", "level": 1, "size": 42 },
                { "id": "close", "about": "C", "level": 1, "size": 12 }
            ]
        })
        .to_string(),
        json!({
            "title": "Doc fault",
            "parts": [
                { "id": "hook", "about": "H" },
                { "id": "demo", "about": "D" },
                { "id": "close", "about": "C" }
            ]
        })
        .to_string(),
    ]);
    let out5 = world.run_with(&ord5, &d5, Some(&m5)).unwrap();
    assert_eq!(out5.state, OrderState::Made, "{:?}", out5.reasons);
    let ch5 = world
        .store
        .chain_of(out5.creations[0].creation, out5.creations[0].version)
        .unwrap()
        .unwrap();
    use cgs::reason::{Cause, CheckStatus};

    let round1_checks: Vec<_> = ch5
        .step
        .iter()
        .find_map(|s| match s {
            cgs::chain::Step::Check { checks, .. } => Some(checks.clone()),
            _ => None,
        })
        .unwrap_or_default();
    assert!(
        round1_checks.iter().any(|c| c.check == "o.format"
            && c.effective_status() == CheckStatus::Failed
            && c.cause == Some(Cause::Model)),
        "expected failed o.format with Cause::Model in round 1: {round1_checks:?}"
    );
    assert!(
        round1_checks
            .iter()
            .all(|c| c.check == "o.format" || c.effective_status() != CheckStatus::Failed),
        "non-format checks must stay unproven/passed (never failed) on form fault: {round1_checks:?}"
    );
    assert!(
        m5.asked.borrow()[1]
            .brief
            .contains("Your last answer was refused.")
    );
    assert!(
        !m5.asked.borrow()[1].brief.contains("part:hook"),
        "no false o.marks fault in round 2: {}",
        m5.asked.borrow()[1].brief
    );

    // Case 6: Large u64 size completes quickly without O(limit) loop or overflow.
    let big_cdso = json!({
        "piece": "cdso", "commit": "4".repeat(40), "digest": Digest::of(b"big").as_str(),
        "asked": "big", "resolved": "big", "about": "Big", "state": "agreed",
        "fields": [
            { "id": "unit", "value": "words", "level": "big", "about": "u" },
            { "id": "size", "value": [1_000_000_000_000u64, 1_000_000_000_000u64], "level": "big", "about": "s" }
        ],
        "parts": [
            { "id": "a", "about": "A", "level": "big", "fields": [
                { "id": "part-size", "value": [1, 10], "level": "big", "about": "ps" }
            ]},
            { "id": "b", "about": "B", "level": "big", "fields": [
                { "id": "part-size", "value": [1, 1_000_000_000_000u64], "level": "big", "about": "ps" }
            ]}
        ],
        "words": [], "examples": []
    });
    let mut ord6 = make_order(json!({
        "topic": "Big", "title": "Big",
        "parts": [{ "id": "a", "about": "A." }, { "id": "b", "about": "B." }],
        "rights": default_rights()
    }));
    ord6.entries.insert("outline".to_owned(), "big".to_owned());
    let d6 = StaticDoor(bundle_value(Map::from_iter([(
        "outline".to_owned(),
        big_cdso,
    )])));
    let out6 = world.run_with(&ord6, &d6, None).unwrap();
    assert_eq!(out6.state, OrderState::Made, "{:?}", out6.reasons);
    assert_eq!(read_doc(&out6).total_size, 1_000_000_000_000);

    // Case 7: Neutral order with brief.parts + size (no cdso) still calls model; and cdso +
    // brief.parts with facts/words still calls model.
    let neutral_door = StaticDoor(bundle_value(Map::new()));
    let ord7 = make_order(json!({
        "topic": "Neutral with parts",
        "facts": ["p95 fell from 19s to 4s"],
        "parts": [
            { "id": "hook", "about": "Mention CI queue", "size": 60 },
            { "id": "body", "about": "Show fix", "size": 120 }
        ],
        "rights": default_rights()
    }));
    let m7 = FakeTextModel::new(vec![
        json!({
            "title": "Neutral with parts",
            "parts": [
                { "id": "hook", "about": "Mention CI queue.", "size": 60 },
                { "id": "body", "about": "Show fix with p95 drop.", "size": 120 }
            ]
        })
        .to_string(),
    ]);
    let out7 = world.run_with(&ord7, &neutral_door, Some(&m7)).unwrap();
    assert_eq!(out7.state, OrderState::Made);
    assert_eq!(m7.asked.borrow().len(), 1);

    // Case 8: `all_hints_mapped` omits L2 child when L1 optional parent is omitted, and unmapped
    // extra `brief.parts` is included rather than silently dropped.
    let nested_opt_cdso = json!({
        "piece": "cdso", "commit": "4".repeat(40), "digest": Digest::of(b"no").as_str(),
        "asked": "no", "resolved": "no", "about": "Nested opt", "state": "agreed",
        "fields": [
            { "id": "flow", "value": "linear", "level": "no", "about": "f" },
            { "id": "unit", "value": "words", "level": "no", "about": "u" },
            { "id": "size", "value": [100, 100], "level": "no", "about": "s" }
        ],
        "parts": [
            { "id": "hook", "about": "Hook", "level": "no", "fields": [
                { "id": "level", "value": 1, "level": "no", "about": "l" },
                { "id": "share", "value": [30, 30], "level": "no", "about": "sh" },
                { "id": "presence", "value": "required", "level": "no", "about": "pr" }
            ]},
            { "id": "section", "about": "Opt Sec", "level": "no", "fields": [
                { "id": "level", "value": 1, "level": "no", "about": "l" },
                { "id": "share", "value": [0, 40], "level": "no", "about": "sh" },
                { "id": "presence", "value": "optional", "level": "no", "about": "pr" }
            ]},
            { "id": "sub", "about": "Sub", "level": "no", "fields": [
                { "id": "level", "value": 2, "level": "no", "about": "l" },
                { "id": "presence", "value": "required", "level": "no", "about": "pr" }
            ]},
            { "id": "close", "about": "Close", "level": "no", "fields": [
                { "id": "level", "value": 1, "level": "no", "about": "l" },
                { "id": "share", "value": [70, 70], "level": "no", "about": "sh" },
                { "id": "presence", "value": "required", "level": "no", "about": "pr" }
            ]}
        ],
        "words": [], "examples": []
    });
    let mut ord8 = make_order(json!({
        "topic": "Omit opt parent",
        "title": "Omit opt parent",
        "parts": [
            { "id": "hook", "about": "Hook." },
            { "id": "close", "about": "Close." }
        ],
        "rights": default_rights()
    }));
    ord8.entries.insert("outline".to_owned(), "no".to_owned());
    let d8 = StaticDoor(bundle_value(Map::from_iter([(
        "outline".to_owned(),
        nested_opt_cdso,
    )])));
    let out8 = world.run_with(&ord8, &d8, None).unwrap();
    assert_eq!(out8.state, OrderState::Made, "{:?}", out8.reasons);
    let doc8 = read_doc(&out8);
    let ids8: Vec<&str> = doc8.parts.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids8, vec!["hook", "close"]);

    let mut ord9 = make_order(json!({
        "topic": "Extra part kept",
        "title": "Extra part kept",
        "parts": [
            { "id": "hook", "about": "Hook." },
            { "id": "demo", "about": "Demo." },
            { "id": "close", "about": "Close." },
            { "id": "appendix", "about": "Extra appendix.", "level": 2, "size": 5 }
        ],
        "rights": default_rights()
    }));
    ord9.entries
        .insert("outline".to_owned(), "launch".to_owned());
    let m9 = FakeTextModel::new(vec![
        json!({
            "title": "Extra part kept",
            "parts": [
                { "id": "hook", "about": "Hook." },
                { "id": "demo", "about": "Demo." },
                { "id": "close", "about": "Close." },
                { "id": "appendix", "about": "Extra appendix." }
            ]
        })
        .to_string(),
    ]);
    let out9 = world.run_with(&ord9, &d5, Some(&m9)).unwrap();
    assert_eq!(out9.state, OrderState::Made, "{:?}", out9.reasons);
    assert!(m9.asked.borrow()[0].brief.contains("- appendix"));
    assert_eq!(read_doc(&out9).parts.last().unwrap().id, "appendix");
}

#[test]
fn an_example_that_says_nothing_is_not_printed() {
    let mut entry = full_cdso_entry();
    entry["examples"].as_array_mut().unwrap().push(json!({
        "level": "launch",
        "id": "silent-one",
        "shows": ["signature"],
        "like": true,
        "note": "  ",
        "files": []
    }));
    let brief = json!({ "topic": "Batch cache launch", "rights": default_rights() });
    let (prompt, _) = compile_from_entry(entry, brief, None);
    assert!(prompt.contains("good-open"), "{prompt}");
    assert!(!prompt.contains("silent-one"), "{prompt}");
}
