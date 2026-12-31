use std::collections::BTreeMap;

use cgs::kit::{Finding, Made, MadeOutput};
use cgs::noun::{By, Digest, Rights};
use cgs::reason::ReasonCode;
use cgs::store::{OrderState, Store};
use serde_json::{Map, Value, json};

use crate::common::{FakeTextModel, StaticDoor, World, bundle_value, default_rights, make_order};

fn find_chain_toml(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(found) = find_chain_toml(&p) {
                return Some(found);
            }
        } else if p.file_name().and_then(|n| n.to_str()) == Some("chain.toml") {
            return Some(p);
        }
    }
    None
}

fn failed_checks_in_chain(chain_text: &str) -> Vec<String> {
    let mut out = std::collections::BTreeSet::new();
    for block in chain_text.split("[[step.checks]]").skip(1) {
        let section = block.split("[[step").next().unwrap_or(block);
        let mut check_id = None;
        let mut status = None;
        let mut passed = None;
        for raw_line in section.lines() {
            let line = raw_line.trim();
            if let Some(val) = line.strip_prefix("check = ") {
                check_id = Some(val.trim_matches('"').to_owned());
            } else if let Some(val) = line.strip_prefix("status = ") {
                status = Some(val.trim_matches('"').to_owned());
            } else if let Some(val) = line.strip_prefix("passed = ") {
                passed = Some(val == "true");
            }
        }
        let is_failed = match (status.as_deref(), passed) {
            (Some("failed"), _) => true,
            (Some(_), _) => false,
            (None, Some(false)) => true,
            _ => false,
        };
        if is_failed && let Some(id) = check_id {
            out.insert(id);
        }
    }
    out.into_iter().collect()
}

fn run_written_check_case(
    brief: Value,
    cdso_entry: Option<Value>,
) -> (OrderState, Vec<ReasonCode>, Vec<String>) {
    let world = World::new("check-case");
    let mut entries = Map::new();
    if let Some(e) = cdso_entry {
        entries.insert("outline".to_owned(), e);
    }
    let door = StaticDoor(bundle_value(entries));
    let mut order = make_order(brief);
    if door.0["entries"].get("outline").is_some() {
        order
            .entries
            .insert("outline".to_owned(), "test-style".to_owned());
    }
    let out = world.run_with(&order, &door, None).unwrap();
    let codes = out.reasons.iter().map(|r| r.code).collect();
    let failed_checks = find_chain_toml(&world.dir.join("store/works"))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|txt| failed_checks_in_chain(&txt))
        .unwrap_or_default()
        .into_iter()
        .filter(|id| !id.starts_with("cdsq."))
        .collect();
    (out.state, codes, failed_checks)
}

fn minimal_cdso(fields: Value, parts: Value) -> Value {
    json!({
        "piece": "cdso",
        "commit": "4".repeat(40),
        "digest": Digest::of(b"cdso-min").as_str(),
        "asked": "test-style",
        "resolved": "test-style",
        "about": "Minimal isolated check style.",
        "state": "agreed",
        "fields": fields,
        "parts": parts,
        "words": [],
        "examples": []
    })
}

fn cdso_with_slots() -> Value {
    json!({
        "piece": "cdso",
        "commit": "4".repeat(40),
        "digest": Digest::of(b"cdso-slots").as_str(),
        "asked": "test-style",
        "resolved": "test-style",
        "about": "Strict outline slots.",
        "state": "agreed",
        "fields": [
            { "id": "unit", "value": "words", "level": "test-style", "about": "unit" },
            { "id": "size", "value": [300, 500], "level": "test-style", "about": "size" },
            { "id": "flow", "value": "linear", "level": "test-style", "about": "flow" }
        ],
        "parts": [
            {
                "id": "hook",
                "about": "Hook",
                "level": "test-style",
                "fields": [
                    { "id": "part-size", "value": [50, 120], "level": "test-style", "about": "ps" },
                    { "id": "share", "value": [15, 35], "level": "test-style", "about": "share" },
                    { "id": "level", "value": 1, "level": "test-style", "about": "level" },
                    { "id": "presence", "value": "required", "level": "test-style", "about": "pres" }
                ]
            },
            {
                "id": "body",
                "about": "Body",
                "level": "test-style",
                "fields": [
                    { "id": "part-size", "value": [200, 350], "level": "test-style", "about": "ps" },
                    { "id": "share", "value": [60, 85], "level": "test-style", "about": "share" },
                    { "id": "level", "value": 1, "level": "test-style", "about": "level" },
                    { "id": "presence", "value": "required", "level": "test-style", "about": "pres" }
                ]
            }
        ],
        "words": [],
        "examples": []
    })
}

#[test]
fn every_check_fails_when_violated() {
    // 1. o.format (isolated): blank title fails ONLY o.format (empty parts also triggers o.size).
    let (state, codes, failed) = run_written_check_case(
        json!({
            "topic": "Blank title",
            "written": {
                "title": "   ",
                "parts": [
                    { "id": "only", "about": "Valid purpose", "level": 1, "size": 100 }
                ]
            },
            "rights": default_rights()
        }),
        None,
    );
    assert_eq!(state, OrderState::Abandoned);
    assert!(codes.contains(&ReasonCode::Format), "{codes:?}");
    assert_eq!(failed, vec!["o.format".to_owned()]);

    // 2. o.unit (isolated): unit mismatch between written and cdso -> only o.unit fails.
    let unit_cdso = minimal_cdso(
        json!([{ "id": "unit", "value": "words", "level": "test-style", "about": "u" }]),
        json!([]),
    );
    let (state, codes, failed) = run_written_check_case(
        json!({
            "topic": "Unit mismatch",
            "written": {
                "title": "Unit mismatch",
                "unit": "slides",
                "parts": [
                    { "id": "hook", "about": "H", "level": 1, "size": 80, "transition": "direct" },
                    { "id": "body", "about": "B", "level": 1, "size": 280 }
                ]
            },
            "rights": default_rights()
        }),
        Some(unit_cdso),
    );
    assert_eq!(state, OrderState::Abandoned);
    assert!(codes.contains(&ReasonCode::OffStyle), "{codes:?}");
    assert_eq!(failed, vec!["o.unit".to_owned()]);

    // 3. o.size (isolated): total size out of cdso range -> only o.size fails.
    let size_cdso = minimal_cdso(
        json!([
            { "id": "unit", "value": "words", "level": "test-style", "about": "u" },
            { "id": "size", "value": [300, 500], "level": "test-style", "about": "s" }
        ]),
        json!([]),
    );
    let (state, codes, failed) = run_written_check_case(
        json!({
            "topic": "Size mismatch",
            "written": {
                "title": "Size mismatch",
                "parts": [
                    { "id": "hook", "about": "H", "level": 1, "size": 100, "transition": "direct" },
                    { "id": "body", "about": "B", "level": 1, "size": 500 }
                ]
            },
            "rights": default_rights()
        }),
        Some(size_cdso),
    );
    assert_eq!(state, OrderState::Abandoned);
    assert!(codes.contains(&ReasonCode::Size), "{codes:?}");
    assert_eq!(failed, vec!["o.size".to_owned()]);

    // 4a. o.part_size (isolated): single part exceeds slot part-size -> only o.part_size fails.
    let part_size_cdso = minimal_cdso(
        json!([{ "id": "unit", "value": "words", "level": "test-style", "about": "u" }]),
        json!([{
            "id": "hook",
            "about": "Hook",
            "level": "test-style",
            "fields": [
                { "id": "part-size", "value": [50, 120], "level": "test-style", "about": "ps" }
            ]
        }]),
    );
    let (state, codes, failed) = run_written_check_case(
        json!({
            "topic": "Part size mismatch",
            "written": {
                "title": "Part size mismatch",
                "parts": [
                    { "id": "hook", "about": "H", "level": 1, "size": 200, "transition": "direct" },
                    { "id": "body", "about": "B", "level": 1, "size": 200 }
                ]
            },
            "rights": default_rights()
        }),
        Some(part_size_cdso),
    );
    assert_eq!(state, OrderState::Abandoned);
    assert!(codes.contains(&ReasonCode::Size), "{codes:?}");
    assert_eq!(failed, vec!["o.part_size".to_owned()]);

    // 4b. o.part_size (isolated): linear level-3 children exceeding level-2 parent -> only o.part_size fails.
    let (state, codes, failed) = run_written_check_case(
        json!({
            "topic": "Nested linear level-3 overflow",
            "flow": "linear",
            "written": {
                "title": "Nested linear level-3 overflow",
                "parts": [
                    { "id": "top", "about": "Top", "level": 1, "size": 100, "transition": "direct" },
                    { "id": "mid", "about": "Mid", "level": 2, "size": 60, "transition": "direct" },
                    { "id": "leaf-a", "about": "Leaf A", "level": 3, "size": 40, "transition": "direct" },
                    { "id": "leaf-b", "about": "Leaf B", "level": 3, "size": 30 }
                ]
            },
            "rights": default_rights()
        }),
        None,
    );
    assert_eq!(state, OrderState::Abandoned);
    assert!(codes.contains(&ReasonCode::Size), "{codes:?}");
    assert_eq!(failed, vec!["o.part_size".to_owned()]);

    // 5a. o.share (isolated): spine share outside cdso range -> only o.share fails.
    let share_cdso = minimal_cdso(
        json!([{ "id": "unit", "value": "words", "level": "test-style", "about": "u" }]),
        json!([{
            "id": "hook",
            "about": "Hook",
            "level": "test-style",
            "fields": [
                { "id": "share", "value": [35, 65], "level": "test-style", "about": "share" }
            ]
        }]),
    );
    let (state, codes, failed) = run_written_check_case(
        json!({
            "topic": "Share mismatch",
            "written": {
                "title": "Share mismatch",
                "parts": [
                    { "id": "hook", "about": "H", "level": 1, "size": 20, "transition": "direct" },
                    { "id": "body", "about": "B", "level": 1, "size": 180 }
                ]
            },
            "rights": default_rights()
        }),
        Some(share_cdso),
    );
    assert_eq!(state, OrderState::Abandoned);
    assert!(codes.contains(&ReasonCode::OffStyle), "{codes:?}");
    assert_eq!(failed, vec!["o.share".to_owned()]);

    // 5b. o.share (isolated): negative / branching non-zero / linear level-2 mismatch -> only o.share fails.
    let (state, _, failed) = run_written_check_case(
        json!({
            "topic": "Branching nonzero share",
            "flow": "branching",
            "written": {
                "title": "Branching nonzero share",
                "parts": [
                    { "id": "hub", "about": "Hub", "level": 1, "size": 100, "transition": "signpost" },
                    { "id": "aside", "about": "Aside", "level": 2, "size": 40, "share": -5.0 }
                ]
            },
            "rights": default_rights()
        }),
        None,
    );
    assert_eq!(state, OrderState::Abandoned);
    assert_eq!(failed, vec!["o.share".to_owned()]);

    let linear_sub_share_cdso = minimal_cdso(
        json!([
            { "id": "unit", "value": "words", "level": "test-style", "about": "u" },
            { "id": "flow", "value": "linear", "level": "test-style", "about": "f" }
        ]),
        json!([{
            "id": "sub",
            "about": "Sub",
            "level": "test-style",
            "fields": [
                { "id": "level", "value": 2, "level": "test-style", "about": "l" },
                { "id": "share", "value": [40, 60], "level": "test-style", "about": "s" }
            ]
        }]),
    );
    let (state, _, failed) = run_written_check_case(
        json!({
            "topic": "Linear sub-part share",
            "written": {
                "title": "Linear sub-part share",
                "parts": [
                    { "id": "parent", "about": "Parent", "level": 1, "size": 100, "transition": "direct" },
                    { "id": "sub", "about": "Sub", "level": 2, "size": 20, "share": 20.0 }
                ]
            },
            "rights": default_rights()
        }),
        Some(linear_sub_share_cdso),
    );
    assert_eq!(state, OrderState::Abandoned);
    assert_eq!(failed, vec!["o.share".to_owned()]);

    // 6. o.level (isolated): starts at level 2 and violates slot level -> only o.level fails.
    let level_cdso = minimal_cdso(
        json!([{ "id": "unit", "value": "words", "level": "test-style", "about": "u" }]),
        json!([{
            "id": "hook",
            "about": "Hook",
            "level": "test-style",
            "fields": [
                { "id": "level", "value": 1, "level": "test-style", "about": "l" }
            ]
        }]),
    );
    let (state, codes, failed) = run_written_check_case(
        json!({
            "topic": "Bad level",
            "written": {
                "title": "Bad level",
                "parts": [
                    { "id": "hook", "about": "H", "level": 2, "size": 80, "transition": "direct" },
                    { "id": "body", "about": "B", "level": 1, "size": 280 }
                ]
            },
            "rights": default_rights()
        }),
        Some(level_cdso),
    );
    assert_eq!(state, OrderState::Abandoned);
    assert!(codes.contains(&ReasonCode::OffStyle), "{codes:?}");
    assert_eq!(failed, vec!["o.level".to_owned()]);

    // 7. o.structure (isolated): missing required slot & transition on final part -> only o.structure fails.
    let struct_cdso = minimal_cdso(
        json!([{ "id": "unit", "value": "words", "level": "test-style", "about": "u" }]),
        json!([
            {
                "id": "hook",
                "about": "Hook",
                "level": "test-style",
                "fields": [
                    { "id": "presence", "value": "required", "level": "test-style", "about": "p" }
                ]
            },
            {
                "id": "body",
                "about": "Body",
                "level": "test-style",
                "fields": [
                    { "id": "presence", "value": "required", "level": "test-style", "about": "p" }
                ]
            }
        ]),
    );
    let (state, codes, failed) = run_written_check_case(
        json!({
            "topic": "Bad structure",
            "written": {
                "title": "Bad structure",
                "parts": [
                    { "id": "hook", "about": "H", "level": 1, "size": 80, "transition": "signpost" }
                ]
            },
            "rights": default_rights()
        }),
        Some(struct_cdso),
    );
    assert_eq!(state, OrderState::Abandoned);
    assert!(codes.contains(&ReasonCode::OffStyle), "{codes:?}");
    assert_eq!(failed, vec!["o.structure".to_owned()]);

    // 8. o.marks: directly running o.marks on a Made missing marks fails with ReasonCode::Mark.
    let valid_doc = cgso::outline::OutlineDoc {
        contract: 1,
        title: "T".to_owned(),
        summary: "S".to_owned(),
        aim: "explain".to_owned(),
        progression: Some("answer-first".to_owned()),
        flow: cgso::brief::FlowKind::Linear,
        unit: "words".to_owned(),
        total_size: 100,
        character: Vec::new(),
        signature: None,
        story: None,
        parts: vec![cgso::outline::OutlinePart {
            id: "a".to_owned(),
            about: "A".to_owned(),
            role: None,
            mode: None,
            level: 1,
            size: 100,
            share: Some(100.0),
            transition: None,
            presence: None,
            slot: None,
            beats: Vec::new(),
            notes: Vec::new(),
        }],
    };
    let fake_made = Made {
        outputs: vec![MadeOutput {
            role: "outline".to_owned(),
            bytes: serde_json::to_vec(&valid_doc).unwrap(),
            media_type: "application/json".to_owned(),
            pixels: None,
            duration_ms: None,
        }],
        alt: BTreeMap::new(),
        captions: Vec::new(),
        language: None,
        rights: Rights {
            holder: "H".to_owned(),
            license: "CC-BY-4.0".to_owned(),
            territories: vec!["001".to_owned()],
            audience: "general".to_owned(),
            third_party: Vec::new(),
        },
        people: Vec::new(),
        settings: Map::new(),
        prompt: None,
        seed: None,
        by: By::CODE,
        used_fields: BTreeMap::new(),
        not_followed: Vec::new(),
        adjustments: Vec::new(),
        check_results: Vec::new(),
        marks: Vec::new(),
    };
    let dummy_order = make_order(json!({ "topic": "T", "rights": default_rights() }));
    assert!(matches!(
        cgso::checks::evaluate("o.marks", &dummy_order, &BTreeMap::new(), &fake_made),
        Finding::Faults(f) if !f.is_empty()
    ));

    // 9. o.language_tag: US spelling under en-GB fails Language check via cgs-tone.
    let mut lang_entries = Map::new();
    lang_entries.insert(
        "tone".to_owned(),
        json!({
            "piece": "cdst",
            "commit": "6".repeat(40),
            "digest": Digest::of(b"cdst-gb").as_str(),
            "asked": "gb",
            "resolved": "gb",
            "about": "British spelling tone.",
            "state": "agreed",
            "fields": [
                { "id": "language-tag", "value": "en-GB", "level": "gb", "about": "lang" }
            ],
            "words": [],
            "examples": []
        }),
    );
    let lang_world = World::new("check-lang");
    let lang_door = StaticDoor(bundle_value(lang_entries));
    let mut lang_order = make_order(json!({
        "topic": "British color test",
        "written": {
            "title": "Plan",
            "parts": [{ "id": "a", "about": "Check color consistency", "level": 1, "size": 50 }]
        },
        "rights": default_rights()
    }));
    lang_order
        .entries
        .insert("tone".to_owned(), "gb".to_owned());
    let lang_out = lang_world.run_with(&lang_order, &lang_door, None).unwrap();
    assert_eq!(lang_out.state, OrderState::Abandoned);
    assert!(
        lang_out
            .reasons
            .iter()
            .any(|r| r.code == ReasonCode::Language),
        "{:?}",
        lang_out.reasons
    );

    // 10. o.prefer_words: avoided term fails OffStyle via cgs-tone.
    let mut pw_entries = Map::new();
    pw_entries.insert(
        "tone".to_owned(),
        json!({
            "piece": "cdst",
            "commit": "6".repeat(40),
            "digest": Digest::of(b"cdst-pw").as_str(),
            "asked": "pw",
            "resolved": "pw",
            "about": "Prefer words tone.",
            "state": "agreed",
            "fields": [
                { "id": "prefer-words", "value": ["utilize -> use", "execute -> run"], "level": "pw", "about": "pw" }
            ],
            "words": [],
            "examples": []
        }),
    );
    let pw_world = World::new("check-prefer-words");
    let pw_door = StaticDoor(bundle_value(pw_entries));
    let mut pw_order = make_order(json!({
        "topic": "Prefer words test",
        "written": {
            "title": "Cache locking fix",
            "parts": [{ "id": "a", "about": "Utilize lock and execute rebuild", "level": 1, "size": 50 }]
        },
        "rights": default_rights()
    }));
    pw_order.entries.insert("tone".to_owned(), "pw".to_owned());
    let pw_out = pw_world.run_with(&pw_order, &pw_door, None).unwrap();
    assert_eq!(pw_out.state, OrderState::Abandoned);
    assert!(
        pw_out
            .reasons
            .iter()
            .any(|r| r.code == ReasonCode::OffStyle),
        "{:?}",
        pw_out.reasons
    );

    // 11. o.heading_case: ALL-CAPS title under heading-case="sentence" fails Type via cgs-tone.
    let mut hc_entries = Map::new();
    hc_entries.insert(
        "tone".to_owned(),
        json!({
            "piece": "cdst",
            "commit": "6".repeat(40),
            "digest": Digest::of(b"cdst-hc").as_str(),
            "asked": "hc",
            "resolved": "hc",
            "about": "Heading case tone.",
            "state": "agreed",
            "fields": [
                { "id": "heading-case", "value": "sentence", "level": "hc", "about": "hc" }
            ],
            "words": [],
            "examples": []
        }),
    );
    let hc_world = World::new("check-heading-case");
    let hc_door = StaticDoor(bundle_value(hc_entries));
    let mut hc_order = make_order(json!({
        "topic": "Heading case test",
        "written": {
            "title": "MAP CACHE LOCKING FIX",
            "parts": [{ "id": "a", "about": "Describe locking repair cleanly", "level": 1, "size": 50 }]
        },
        "rights": default_rights()
    }));
    hc_order.entries.insert("tone".to_owned(), "hc".to_owned());
    let hc_out = hc_world.run_with(&hc_order, &hc_door, None).unwrap();
    assert_eq!(hc_out.state, OrderState::Abandoned);
    assert!(
        hc_out.reasons.iter().any(|r| r.code == ReasonCode::Type),
        "{:?}",
        hc_out.reasons
    );
}

#[test]
fn cdsq_code_checks_are_answered_and_model_person_checks_stay_open() {
    let world = World::new("cdsq-answers");
    let mut entry = cdso_with_slots();
    entry["fields"].as_array_mut().unwrap().extend([
        json!({ "id": "character", "value": ["clear"], "level": "test-style", "about": "c" }),
        json!({ "id": "signature", "value": "Lead with claim", "level": "test-style", "about": "s" }),
        json!({ "id": "never", "value": ["fluff"], "level": "test-style", "about": "n" }),
        json!({ "id": "aim", "value": "explain", "level": "test-style", "about": "a" }),
        json!({ "id": "progression", "value": "answer-first", "level": "test-style", "about": "p" }),
    ]);
    let tone_entry = json!({
        "piece": "cdst",
        "commit": "6".repeat(40),
        "digest": Digest::of(b"cdst-answers").as_str(),
        "asked": "clear",
        "resolved": "clear",
        "about": "Clear tone.",
        "state": "agreed",
        "fields": [
            { "id": "character", "value": ["clear"], "level": "clear", "about": "c" },
            { "id": "formality", "value": "neutral", "level": "clear", "about": "f" },
            { "id": "language-tag", "value": "en-GB", "level": "clear", "about": "lang" },
            { "id": "prefer-words", "value": ["utilize -> use"], "level": "clear", "about": "pw" },
            { "id": "heading-case", "value": "sentence", "level": "clear", "about": "hc" }
        ],
        "words": [],
        "examples": []
    });
    let mut entries = Map::new();
    entries.insert("outline".to_owned(), entry);
    entries.insert("tone".to_owned(), tone_entry);
    let door = StaticDoor(bundle_value(entries));

    let mut order = make_order(json!({
        "topic": "Aligned outline",
        "rights": default_rights()
    }));
    order
        .entries
        .insert("outline".to_owned(), "test-style".to_owned());
    order.entries.insert("tone".to_owned(), "clear".to_owned());

    let model = FakeTextModel::new(vec![
        json!({
            "title": "Aligned outline",
            "parts": [
                { "id": "hook", "about": "Open with problem" },
                { "id": "body", "about": "Explain mechanism" }
            ]
        })
        .to_string(),
    ]);

    let out = world.run_with(&order, &door, Some(&model)).unwrap();
    assert_eq!(out.state, OrderState::Made, "{:?}", out.reasons);

    // Every non-code check in cdsq/checks/outline.toml and tone.toml stays open/unproven.
    for open_field in [
        "character",
        "signature",
        "never",
        "aim",
        "progression",
        "flow",
        "presence",
    ] {
        assert!(
            out.open_checks
                .iter()
                .any(|oc| oc.category == "outline" && oc.field == open_field),
            "expected open_check for {open_field}: {:?}",
            out.open_checks
        );
    }
    for open_tone in ["character", "formality"] {
        assert!(
            out.open_checks
                .iter()
                .any(|oc| oc.category == "tone" && oc.field == open_tone),
            "expected open_check for tone.{open_tone}: {:?}",
            out.open_checks
        );
    }
    for code_field in ["unit", "size", "part-size", "share", "level"] {
        assert!(
            !out.open_checks
                .iter()
                .any(|oc| oc.category == "outline" && oc.field == code_field),
            "code check {code_field} should be answered by cgso, not left open"
        );
    }
    for code_tone in ["language-tag", "prefer-words", "heading-case"] {
        assert!(
            !out.open_checks
                .iter()
                .any(|oc| oc.category == "tone" && oc.field == code_tone),
            "code check tone.{code_tone} should be answered by cgso, not left open"
        );
    }

    let chain = world
        .store
        .chain_of(out.creations[0].creation, out.creations[0].version)
        .unwrap()
        .unwrap();
    let check_entries: Vec<_> = chain
        .step
        .iter()
        .flat_map(|s| match s {
            cgs::chain::Step::Check { checks, .. } => checks.clone(),
            _ => Vec::new(),
        })
        .collect();
    for id in [
        "cdsq.outline.unit",
        "cdsq.outline.size",
        "cdsq.outline.part-size",
        "cdsq.outline.share",
        "cdsq.outline.level",
        "cdsq.tone.prefer-words",
        "cdsq.tone.heading-case",
    ] {
        assert!(
            check_entries.iter().any(|c| c.check == id && c.passed),
            "expected answered cdsq check {id} to be recorded as passed: {check_entries:?}"
        );
    }
    assert!(
        check_entries.iter().any(|c| {
            c.check == "cdsq.tone.language-tag" && c.tool.as_deref() == Some("cgso/o.language_tag")
        }),
        "expected cdsq.tone.language-tag to be answered by cgso/o.language_tag: {check_entries:?}"
    );
    assert!(
        !check_entries
            .iter()
            .any(|c| c.check == "cdsq.outline.character" && c.passed),
        "character is a non-code check and must never pass"
    );
    assert!(
        !check_entries
            .iter()
            .any(|c| c.check == "cdsq.tone.formality" && c.passed),
        "tone.formality is a non-code check and must never pass"
    );

    // Invalid cdso size=[200, 100] (no brief.size) or example-set outline.size must leave
    // cdsq.outline.size unproven (never falsely passed = true).
    let mut bad_size_cdso = minimal_cdso(
        json!([
            { "id": "unit", "value": "words", "level": "test-style", "about": "u" },
            { "id": "size", "value": [200, 100], "level": "test-style", "about": "s" }
        ]),
        json!([]),
    );
    let mut bad_entries = Map::new();
    bad_entries.insert("outline".to_owned(), bad_size_cdso.clone());
    let bad_door = StaticDoor(bundle_value(bad_entries));
    let mut bad_order = make_order(json!({
        "topic": "Invalid size cdso",
        "written": {
            "title": "Plan",
            "parts": [{ "id": "a", "about": "A", "level": 1, "size": 50 }]
        },
        "rights": default_rights()
    }));
    bad_order
        .entries
        .insert("outline".to_owned(), "test-style".to_owned());
    let bad_out = world.run_with(&bad_order, &bad_door, None).unwrap();
    assert_eq!(bad_out.state, OrderState::Made);
    let bad_chain = world
        .store
        .chain_of(bad_out.creations[0].creation, bad_out.creations[0].version)
        .unwrap()
        .unwrap();
    let bad_checks: Vec<_> = bad_chain
        .step
        .iter()
        .flat_map(|s| match s {
            cgs::chain::Step::Check { checks, .. } => checks.clone(),
            _ => Vec::new(),
        })
        .collect();
    assert!(
        !bad_checks
            .iter()
            .any(|c| c.check == "cdsq.outline.size" && c.passed),
        "invalid cdso.size must leave cdsq.outline.size unproven: {bad_checks:?}"
    );

    bad_size_cdso["fields"].as_array_mut().unwrap()[1]["value"] = Value::Null;
    bad_size_cdso["fields"].as_array_mut().unwrap()[1]["example"] = json!({
        "id": "size-ex",
        "level": "test-style",
        "note": "Keep brisk."
    });
    let mut ex_entries = Map::new();
    ex_entries.insert("outline".to_owned(), bad_size_cdso);
    let ex_door = StaticDoor(bundle_value(ex_entries));
    let mut ex_order = make_order(json!({
        "topic": "Example size cdso",
        "written": {
            "title": "Plan",
            "parts": [{ "id": "a", "about": "A", "level": 1, "size": 50 }]
        },
        "rights": default_rights()
    }));
    ex_order
        .entries
        .insert("outline".to_owned(), "test-style".to_owned());
    let ex_out = world.run_with(&ex_order, &ex_door, None).unwrap();
    let ex_chain = world
        .store
        .chain_of(ex_out.creations[0].creation, ex_out.creations[0].version)
        .unwrap()
        .unwrap();
    let ex_checks: Vec<_> = ex_chain
        .step
        .iter()
        .flat_map(|s| match s {
            cgs::chain::Step::Check { checks, .. } => checks.clone(),
            _ => Vec::new(),
        })
        .collect();
    assert!(
        !ex_checks
            .iter()
            .any(|c| c.check == "cdsq.outline.size" && c.passed),
        "example-set cdso.size must leave cdsq.outline.size unproven: {ex_checks:?}"
    );
}

#[test]
fn unparseable_or_zero_total_returns_unproven_never_pass_and_marks_dedup() {
    let dummy_order = make_order(json!({ "topic": "T", "rights": default_rights() }));
    let malformed_made = Made {
        outputs: vec![MadeOutput {
            role: "outline".to_owned(),
            bytes: b"{not valid json".to_vec(),
            media_type: "application/json".to_owned(),
            pixels: None,
            duration_ms: None,
        }],
        alt: BTreeMap::new(),
        captions: Vec::new(),
        language: None,
        rights: Rights {
            holder: "H".to_owned(),
            license: "CC-BY-4.0".to_owned(),
            territories: vec!["001".to_owned()],
            audience: "general".to_owned(),
            third_party: Vec::new(),
        },
        people: Vec::new(),
        settings: Map::new(),
        prompt: None,
        seed: None,
        by: By::CODE,
        used_fields: BTreeMap::new(),
        not_followed: Vec::new(),
        adjustments: Vec::new(),
        check_results: Vec::new(),
        marks: Vec::new(),
    };
    let checks = cgso::checks::all();
    for chk in &checks {
        let finding =
            cgso::checks::evaluate(chk.id(), &dummy_order, &BTreeMap::new(), &malformed_made);
        if chk.id() == "o.format" {
            assert!(matches!(finding, Finding::Faults(_)), "{}", chk.id());
        } else {
            assert!(
                matches!(finding, Finding::Unproven { .. }),
                "expected Unproven for {} on malformed JSON, got {:?}",
                chk.id(),
                finding
            );
        }
    }

    // `spine_total == 0` -> `o.share` returns Finding::Unproven, never Finding::Pass.
    let zero_doc = cgso::outline::OutlineDoc {
        contract: 1,
        title: "Zero".to_owned(),
        summary: "S".to_owned(),
        aim: "explain".to_owned(),
        progression: None,
        flow: cgso::brief::FlowKind::Linear,
        unit: "words".to_owned(),
        total_size: 0,
        character: Vec::new(),
        signature: None,
        story: None,
        parts: vec![cgso::outline::OutlinePart {
            id: "a".to_owned(),
            about: "A".to_owned(),
            role: None,
            mode: None,
            level: 1,
            size: 0,
            share: None,
            transition: None,
            presence: None,
            slot: None,
            beats: Vec::new(),
            notes: Vec::new(),
        }],
    };
    let zero_made = Made {
        outputs: vec![
            MadeOutput {
                role: "outline".to_owned(),
                bytes: serde_json::to_vec(&zero_doc).unwrap(),
                media_type: "application/json".to_owned(),
                pixels: None,
                duration_ms: None,
            },
            MadeOutput {
                role: "outline".to_owned(),
                bytes: b"# Zero\n## a (0 words)\n".to_vec(),
                media_type: "text/markdown".to_owned(),
                pixels: None,
                duration_ms: None,
            },
        ],
        marks: cgso::outline::build_marks(&zero_doc),
        ..malformed_made
    };
    assert!(matches!(
        cgso::checks::evaluate("o.share", &dummy_order, &BTreeMap::new(), &zero_made),
        Finding::Unproven { .. }
    ));

    // Duplicate part ids in written outline emit deduplicated marks so o.format reports Format
    // rather than cgs aborting Unavailable on duplicate Mark ids.
    let (dup_state, dup_codes, dup_failed) = run_written_check_case(
        json!({
            "topic": "Dup ids",
            "written": {
                "title": "Dup ids",
                "parts": [
                    { "id": "sec", "about": "First", "level": 1, "size": 50, "transition": "direct" },
                    { "id": "sec", "about": "Second", "level": 1, "size": 50 }
                ]
            },
            "rights": default_rights()
        }),
        None,
    );
    assert_eq!(dup_state, OrderState::Abandoned);
    assert!(dup_codes.contains(&ReasonCode::Format), "{dup_codes:?}");
    assert_eq!(dup_failed, vec!["o.format".to_owned()]);
}

#[test]
fn normalize_doc_never_falls_back_by_position_or_inherits_boundary_transitions() {
    use cgso::brief::{Brief, FlowKind, OutlineDraft, OutlinePartDraft};
    use cgso::style::{Presence, ResolvedOutline, ResolvedPartSpec};

    let make_spec = |id: &str, role: &str, transition: &str| ResolvedPartSpec {
        id: id.to_owned(),
        about: id.to_owned(),
        role: Some(role.to_owned()),
        mode: Some("text".to_owned()),
        part_size: None,
        share: None,
        level: 1,
        level_explicit: true,
        transition: Some(transition.to_owned()),
        presence: Presence::Optional,
        presence_explicit: true,
    };
    let mut resolved = ResolvedOutline::neutral();
    resolved.flow = FlowKind::Linear;
    resolved.parts = vec![
        make_spec("hook", "hook", "contrast"),
        make_spec("close", "action", "signpost"),
    ];
    let brief_map = json!({ "topic": "T", "rights": default_rights() })
        .as_object()
        .unwrap()
        .clone();
    let brief = Brief::from_map(&brief_map).unwrap();
    let plan = resolved.into_plan(&brief, false);

    // Written draft puts an unslotted `custom` part at index 0 and omits transition on final
    // `close` (at index 1). `custom` must NOT inherit `hook`'s role by index, and `close` must
    // NOT inherit `transition` onto the final part.
    let doc = cgso::outline::normalize_doc(
        OutlineDraft {
            title: "T".to_owned(),
            summary: None,
            aim: None,
            progression: None,
            flow: Some(FlowKind::Linear),
            unit: Some("words".to_owned()),
            parts: vec![
                OutlinePartDraft {
                    id: "custom".to_owned(),
                    about: "Custom opener".to_owned(),
                    role: None,
                    mode: None,
                    level: Some(1),
                    size: 50,
                    share: None,
                    transition: None,
                    presence: None,
                    slot: None,
                    beats: Vec::new(),
                    notes: Vec::new(),
                },
                OutlinePartDraft {
                    id: "close".to_owned(),
                    about: "Ending".to_owned(),
                    role: None,
                    mode: None,
                    level: Some(1),
                    size: 50,
                    share: None,
                    transition: None,
                    presence: None,
                    slot: None,
                    beats: Vec::new(),
                    notes: Vec::new(),
                },
            ],
        },
        &plan,
        &brief,
        None,
    );
    assert_eq!(
        doc.parts[0].role, None,
        "no positional fallback onto custom"
    );
    assert_eq!(doc.parts[1].role.as_deref(), Some("action"));
    assert_eq!(
        doc.parts[1].transition, None,
        "must not inherit transition onto final part"
    );

    // Under RandomAccess, even matched non-final slot must never inherit `transition`.
    let mut rand_plan = plan;
    rand_plan.flow = FlowKind::RandomAccess;
    let rand_doc = cgso::outline::normalize_doc(
        OutlineDraft {
            title: "R".to_owned(),
            summary: None,
            aim: None,
            progression: None,
            flow: Some(FlowKind::RandomAccess),
            unit: Some("words".to_owned()),
            parts: vec![
                OutlinePartDraft {
                    id: "hook".to_owned(),
                    about: "Entry A".to_owned(),
                    role: None,
                    mode: None,
                    level: Some(1),
                    size: 50,
                    share: None,
                    transition: None,
                    presence: None,
                    slot: None,
                    beats: Vec::new(),
                    notes: Vec::new(),
                },
                OutlinePartDraft {
                    id: "close".to_owned(),
                    about: "Entry B".to_owned(),
                    role: None,
                    mode: None,
                    level: Some(1),
                    size: 50,
                    share: None,
                    transition: None,
                    presence: None,
                    slot: None,
                    beats: Vec::new(),
                    notes: Vec::new(),
                },
            ],
        },
        &rand_plan,
        &brief,
        None,
    );
    assert_eq!(rand_doc.parts[0].transition, None);
    assert_eq!(rand_doc.parts[1].transition, None);
}
