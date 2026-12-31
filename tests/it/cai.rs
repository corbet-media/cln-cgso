use cgs::Code;
use cgs::door::FileDoor;
use cgs::kit;
use cgs::models::{FileCai, ModelProfile, ProfileLimits, ProfileRule, Profiles, Wait};
use cgs::noun::{By, Digest, Order, OrderId};
use cgs::spend::StoreApprovals;
use cgs::store::{OrderState, Store, VersionQuery};
use cgso::Outlines;
use serde_json::{Map, Value, json};

use crate::common::{World, assert_holds_caic, default_rights, make_order, write_bundle_file};

fn seed_reference_input(world: &World, door: &FileDoor) -> cgs::noun::VersionRef {
    let seed = make_order(json!({
        "topic": "Background notes",
        "written": {
            "title": "Background notes",
            "parts": [
                { "id": "facts", "about": "Key latency numbers.", "role": "context", "mode": "text", "level": 1, "size": 100 }
            ]
        },
        "rights": default_rights()
    }));
    let out = world.run_with(&seed, door, None).unwrap();
    out.creations[0]
}

fn valid_model_reply_json() -> Vec<u8> {
    serde_json::to_vec_pretty(&json!({
        "title": "Cache rollout plan",
        "summary": "Three-part outline with explicit latency proof.",
        "aim": "persuade",
        "progression": "problem-solution",
        "flow": "linear",
        "unit": "words",
        "parts": [
            { "id": "hook", "about": "Show cold-start p99 latency.", "role": "hook", "mode": "text", "level": 1, "size": 90, "transition": "contrast" },
            { "id": "solution", "about": "Describe shared artifact cache.", "role": "solution", "mode": "demo", "level": 1, "size": 240, "transition": "signpost" },
            { "id": "action", "about": "Roll out across CI runners.", "role": "action", "mode": "text", "level": 1, "size": 90 }
        ]
    }))
    .unwrap()
}

fn write_result(
    exchange: &std::path::Path,
    order_id: OrderId,
    round: u32,
    result_extra: Value,
    output_file: Option<(&str, &[u8])>,
) {
    let key = format!("{order_id}.{round}");
    let out_dir = exchange.join(&key).join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    if let Some((rel, bytes)) = output_file {
        let p = out_dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, bytes).unwrap();
    }
    let mut result = json!({
        "version": 1,
        "order_id": order_id.to_string(),
        "slice_id": order_id.to_string(),
        "request_id": key,
        "job_id": format!("job-{round}"),
        "failure_class": "none"
    });
    result
        .as_object_mut()
        .unwrap()
        .extend(result_extra.as_object().unwrap().clone());
    assert_holds_caic("result", &result);
    std::fs::write(out_dir.join("result.json"), result.to_string()).unwrap();
}

#[test]
fn request_matches_caic_schema_and_carries_kind_inputs_zone_tier_model_seed() {
    let world = World::new("cai-schema");
    let bundle_path = world.dir.join("bundle.json");
    write_bundle_file(&bundle_path, Map::new());
    let door = FileDoor::new(&bundle_path);
    let input_ref = seed_reference_input(&world, &door);

    let exchange = world.dir.join("exchange");
    let cai = FileCai::new(&exchange, Wait::NowAnyTier);

    let mut order: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": cgso::brief::KIND,
        "tier": "standard",
        "zone": "confidential",
        "model": "example-text-model",
        "limits": { "costLimit": { "amount": "0.50", "currency": "USD" } },
        "inputs": [{
            "role": "reference",
            "creation": input_ref.creation,
            "version": input_ref.version
        }],
        "brief": {
            "topic": "Cache rollout plan",
            "aim": "persuade",
            "progression": "problem-solution",
            "flow": "linear",
            "unit": "words",
            "size": [350, 500],
            "seed": 77,
            "rights": default_rights()
        },
        "requestedAt": "2026-12-29T01:00:00.000Z[UTC]"
    }))
    .unwrap();
    order.approval = Some(world.grant_approval(order.order, "0.50", Some("example-text-model")));
    let approvals = StoreApprovals(&world.store);

    let mut env = world.env(&order, &door);
    env.approvals = &approvals;
    env.models = Some(&cai);

    // First call writes request.json and returns Unavailable (still waiting).
    let err = kit::run(&Outlines, &order, &env).unwrap_err();
    assert_eq!(err.code, Code::Unavailable);

    let key = format!("{}.1", order.order);
    let req_bytes = std::fs::read(cai.request_path(&key)).unwrap();
    let sent: Value = serde_json::from_slice(&req_bytes).unwrap();
    assert_holds_caic("job-request", &sent);
    assert_eq!(sent["kind"], "text-generation");
    assert_eq!(sent["zone"], "confidential");
    assert_eq!(sent["tier"], "standard");
    assert_eq!(sent["model"], "example-text-model");
    assert_eq!(sent["seed"], 77);
    assert_eq!(sent["price_limit"]["amount"], "0.50");
    assert!(sent.get("want").is_none(), "text-generation omits want");
    assert_eq!(sent["inputs"][0]["role"], "reference");
    assert_eq!(sent["inputs"][0]["path"], "inputs/reference-1.json");
    assert_eq!(sent["inputs"][1]["role"], "reference");
    assert_eq!(sent["inputs"][1]["path"], "inputs/reference-2.md");
}

#[test]
fn all_prepared_cai_answers_are_handled_without_retried_paid_calls() {
    let world = World::new("cai-answers");
    let bundle_path = world.dir.join("bundle.json");
    write_bundle_file(&bundle_path, Map::new());
    let door = FileDoor::new(&bundle_path);
    let approvals = StoreApprovals(&world.store);

    let make_cai_order = |rounds: u32, cost_limit: Option<&str>| -> Order {
        let mut o = make_order(json!({
            "topic": "Cache rollout plan",
            "aim": "persuade",
            "progression": "problem-solution",
            "flow": "linear",
            "unit": "words",
            "size": [350, 500],
            "rights": default_rights()
        }));
        o.limits.rounds = Some(rounds);
        if let Some(lim) = cost_limit {
            o.limits.cost_limit = Some(cgs::noun::Money {
                amount: cgs::noun::Amount::parse(lim).unwrap(),
                currency: "USD".to_owned(),
            });
            o.approval = Some(world.grant_approval(o.order, lim, None));
        }
        o
    };

    // 1 & 2. Still waiting -> then Completed.
    {
        let exchange = world.dir.join("ex-completed");
        let cai = FileCai::new(&exchange, Wait::NowAnyTier);
        let order = make_cai_order(3, Some("1.00"));
        let mut env = world.env(&order, &door);
        env.approvals = &approvals;
        env.models = Some(&cai);

        let err = kit::run(&Outlines, &order, &env).unwrap_err();
        assert_eq!(err.code, Code::Unavailable);
        assert_eq!(
            world.store.order(order.order).unwrap().unwrap().state,
            OrderState::Accepted
        );

        let reply = valid_model_reply_json();
        write_result(
            &exchange,
            order.order,
            1,
            json!({
                "execution": "completed",
                "maker": "maker-a",
                "model": "text-1",
                "session_id": "ses-1",
                "usage": { "cost": { "amount": "0.02", "currency": "USD" } },
                "output": {
                    "path": "outline.json",
                    "sha256": Digest::of(&reply).hex(),
                    "media_type": "application/json"
                }
            }),
            Some(("outline.json", &reply)),
        );
        let out = kit::run(&Outlines, &order, &env).unwrap();
        assert_eq!(out.state, OrderState::Made);
        assert!(!exchange.join(format!("{}.2", order.order)).exists());

        let info = world
            .store
            .info(out.creations[0].creation, VersionQuery::Latest)
            .unwrap();
        assert_eq!(info.outputs.len(), 2);
        let chain = world
            .store
            .chain_of(info.creation, info.version)
            .unwrap()
            .unwrap();
        assert!(matches!(
            chain.step.iter().find_map(|s| match s {
                cgs::chain::Step::Make { by, .. } => Some(by.as_ref()),
                _ => None,
            }),
            Some(By::Model { model: Some(m), .. }) if m == "text-1"
        ));
        assert_eq!(
            chain.step.iter().find_map(|s| match s {
                cgs::chain::Step::Make { settings, .. } => settings.get("modelProfile").cloned(),
                _ => None,
            }),
            Some(Value::Null)
        );
    }

    // 3. no_offer -> abandoned, 1 request only.
    {
        let exchange = world.dir.join("ex-no-offer");
        let cai = FileCai::new(&exchange, Wait::NowAnyTier);
        let order = make_cai_order(3, None);
        let mut env = world.env(&order, &door);
        env.approvals = &approvals;
        env.models = Some(&cai);

        assert_eq!(
            kit::run(&Outlines, &order, &env).unwrap_err().code,
            Code::Unavailable
        );
        write_result(
            &exchange,
            order.order,
            1,
            json!({ "execution": "no_offer", "failure_class": "none" }),
            None,
        );
        let out = kit::run(&Outlines, &order, &env).unwrap();
        assert_eq!(out.state, OrderState::Abandoned);
        assert!(!exchange.join(format!("{}.2", order.order)).exists());
    }

    // 4. refused by vendor's filter -> abandoned, 1 request only.
    {
        let exchange = world.dir.join("ex-refused");
        let cai = FileCai::new(&exchange, Wait::NowAnyTier);
        let order = make_cai_order(3, None);
        let mut env = world.env(&order, &door);
        env.approvals = &approvals;
        env.models = Some(&cai);

        assert_eq!(
            kit::run(&Outlines, &order, &env).unwrap_err().code,
            Code::Unavailable
        );
        write_result(
            &exchange,
            order.order,
            1,
            json!({ "execution": "failed", "failure_class": "refused" }),
            None,
        );
        let out = kit::run(&Outlines, &order, &env).unwrap();
        assert_eq!(out.state, OrderState::Abandoned);
        assert!(!exchange.join(format!("{}.2", order.order)).exists());
    }

    // 5. failed with unknown cost on a paid order -> stops further paid requests.
    {
        let exchange = world.dir.join("ex-failed");
        let cai = FileCai::new(&exchange, Wait::NowAnyTier);
        let order = make_cai_order(2, Some("1.00"));
        let mut env = world.env(&order, &door);
        env.approvals = &approvals;
        env.models = Some(&cai);

        assert_eq!(
            kit::run(&Outlines, &order, &env).unwrap_err().code,
            Code::Unavailable
        );
        write_result(
            &exchange,
            order.order,
            1,
            json!({
                "execution": "failed",
                "failure_class": "transport",
                "usage": { "cost": null }
            }),
            None,
        );
        // Root stops further paid attempts immediately when previous round cost is unknown.
        let out = kit::run(&Outlines, &order, &env).unwrap();
        assert_eq!(out.state, OrderState::Abandoned);
        assert!(out.paid_stopped.is_some(), "{out:?}");
        assert!(!exchange.join(format!("{}.2", order.order)).exists());
    }

    // 6. wrong file type (e.g. image/png) -> Conflict, cost recorded, NO second request.
    {
        let exchange = world.dir.join("ex-wrong-type");
        let cai = FileCai::new(&exchange, Wait::NowAnyTier);
        let order = make_cai_order(3, Some("1.00"));
        let mut env = world.env(&order, &door);
        env.approvals = &approvals;
        env.models = Some(&cai);

        assert_eq!(
            kit::run(&Outlines, &order, &env).unwrap_err().code,
            Code::Unavailable
        );
        let bytes = b"not text";
        write_result(
            &exchange,
            order.order,
            1,
            json!({
                "execution": "completed",
                "maker": "maker-a",
                "model": "text-1",
                "session_id": "ses-1",
                "usage": { "cost": { "amount": "0.05", "currency": "USD" } },
                "output": {
                    "path": "pic.png",
                    "sha256": Digest::of(bytes).hex(),
                    "media_type": "image/png"
                }
            }),
            Some(("pic.png", bytes)),
        );
        let err = kit::run(&Outlines, &order, &env).unwrap_err();
        assert_eq!(err.code, Code::Conflict);
        assert!(err.reason.contains("wrong file type"), "{}", err.reason);
        assert!(!exchange.join(format!("{}.2", order.order)).exists());
        let rec = world.store.order(order.order).unwrap().unwrap();
        assert_eq!(rec.spend[0].cost.as_ref().unwrap().amount.as_str(), "0.05");
    }

    // 7a. empty answer (0 bytes) -> failed o.format check (Cause::Model) goes into next round, cost recorded.
    // 7b. truncated JSON -> failed o.format check (Cause::Model) goes into next round, cost recorded.
    for (label, bytes) in [
        ("empty", b"".as_slice()),
        ("truncated", b"{\"title\":\"Cut off".as_slice()),
    ] {
        let exchange = world.dir.join(format!("ex-{label}"));
        let cai = FileCai::new(&exchange, Wait::NowAnyTier);
        let order = make_cai_order(2, Some("1.00"));
        let mut env = world.env(&order, &door);
        env.approvals = &approvals;
        env.models = Some(&cai);

        assert_eq!(
            kit::run(&Outlines, &order, &env).unwrap_err().code,
            Code::Unavailable
        );
        write_result(
            &exchange,
            order.order,
            1,
            json!({
                "execution": "completed",
                "maker": "maker-a",
                "model": "text-1",
                "session_id": "ses-1",
                "usage": { "cost": { "amount": "0.03", "currency": "USD" } },
                "output": {
                    "path": "outline.json",
                    "sha256": Digest::of(bytes).hex(),
                    "media_type": "application/json"
                }
            }),
            Some(("outline.json", bytes)),
        );
        // Round 1 failed o.format (Cause::Model) -> kit moves to round 2 and writes request 2.
        let err = kit::run(&Outlines, &order, &env).unwrap_err();
        assert_eq!(err.code, Code::Unavailable, "{label}");
        assert!(
            exchange.join(format!("{}.2", order.order)).exists(),
            "{label}: form fault must advance to round 2"
        );
        let rec = world.store.order(order.order).unwrap().unwrap();
        assert_eq!(rec.spend[0].cost.as_ref().unwrap().amount.as_str(), "0.03");
    }
}

#[test]
fn never_paid_without_root_approval() {
    let world = World::new("cai-no-approval");
    let bundle_path = world.dir.join("bundle.json");
    write_bundle_file(&bundle_path, Map::new());
    let door = FileDoor::new(&bundle_path);
    let exchange = world.dir.join("exchange");
    let cai = FileCai::new(&exchange, Wait::NowAnyTier);

    let mut paid = make_order(json!({
        "topic": "Paid order without approval",
        "rights": default_rights()
    }));
    paid.limits.cost_limit = Some(cgs::noun::Money {
        amount: cgs::noun::Amount::parse("0.50").unwrap(),
        currency: "USD".to_owned(),
    });

    let err = world.run_with(&paid, &door, Some(&cai)).unwrap_err();
    assert_eq!(err.code, Code::NeedsApproval);
    assert!(!exchange.exists());
}

#[test]
fn root_profiles_port_enforces_prompt_chars_cannot_seed_and_unsupported_fields() {
    struct MockProfiles {
        named: ModelProfile,
        tiny: ModelProfile,
    }
    impl Profiles for MockProfiles {
        fn sheets(&self, kind: &str, model: Option<&str>) -> cgs::Result<Vec<ModelProfile>> {
            if kind != "text-generation" {
                return Ok(Vec::new());
            }
            match model {
                Some("no-seed-model") => Ok(vec![self.named.clone()]),
                Some(_) => Ok(Vec::new()),
                None => Ok(vec![self.tiny.clone()]),
            }
        }
    }

    let world = World::new("cai-profile-limits");
    let bundle_path = world.dir.join("bundle.json");
    let mut entries = Map::new();
    entries.insert(
        "tone".to_owned(),
        json!({
            "piece": "cdst",
            "commit": "6".repeat(40),
            "digest": Digest::of(b"cdst-prof").as_str(),
            "asked": "direct",
            "resolved": "direct",
            "about": "Tone",
            "state": "agreed",
            "fields": [
                { "id": "formality", "value": "neutral", "level": "direct", "about": "f" }
            ],
            "words": [],
            "examples": []
        }),
    );
    write_bundle_file(&bundle_path, entries);
    let door = FileDoor::new(&bundle_path);
    let exchange = world.dir.join("exchange-profile");
    let cai = FileCai::new(&exchange, Wait::NowAnyTier);
    let approvals = StoreApprovals(&world.store);

    let profiles = MockProfiles {
        named: ModelProfile {
            model: "no-seed-model".to_owned(),
            reader: "text".to_owned(),
            kinds: vec!["text-generation".to_owned()],
            offered: true,
            revision: "1".to_owned(),
            read: Some("text".to_owned()),
            rules: vec![ProfileRule {
                id: "r1".to_owned(),
                text: "Return JSON.".to_owned(),
                source: "cai".to_owned(),
            }],
            limits: ProfileLimits {
                prompt_chars: Some(8000),
                ..ProfileLimits::default()
            },
            cannot: vec!["seed".to_owned()],
        },
        tiny: ModelProfile {
            model: "tiny-model".to_owned(),
            reader: "text".to_owned(),
            kinds: vec!["text-generation".to_owned()],
            offered: true,
            revision: "1".to_owned(),
            read: Some("text".to_owned()),
            rules: Vec::new(),
            limits: ProfileLimits {
                prompt_chars: Some(40),
                ..ProfileLimits::default()
            },
            cannot: Vec::new(),
        },
    };

    // 1. `cannot: ["seed"]` with `brief.seed = Some(42)` is refused by `cgs::kit` before calling cai.
    let mut seed_order = make_order(json!({
        "topic": "Profile enforcement check",
        "seed": 42,
        "rights": default_rights()
    }));
    seed_order.model = Some("no-seed-model".to_owned());
    seed_order.approval =
        Some(world.grant_approval(seed_order.order, "0.50", Some("no-seed-model")));
    let mut env_seed = world.env(&seed_order, &door);
    env_seed.approvals = &approvals;
    env_seed.models = Some(&cai);
    env_seed.profiles = Some(&profiles);
    let err = kit::run(&Outlines, &seed_order, &env_seed).unwrap_err();
    assert_eq!(err.code, Code::Invalid);
    assert!(err.reason.contains("seed"), "{}", err.reason);
    assert!(!exchange.exists(), "must refuse before calling model");

    // 2. Exceeding `prompt_chars` is refused by `cgs::kit` before calling cai.
    let no_seed_order = make_order(json!({
        "topic": "Short limit rejection",
        "rights": default_rights()
    }));
    let mut env_tiny = world.env(&no_seed_order, &door);
    env_tiny.approvals = &approvals;
    env_tiny.models = Some(&cai);
    env_tiny.profiles = Some(&profiles);
    let err = kit::run(&Outlines, &no_seed_order, &env_tiny).unwrap_err();
    assert_eq!(err.code, Code::Invalid);
    assert!(err.reason.contains("limit"), "{}", err.reason);
    assert!(!exchange.exists(), "must refuse before calling model");

    // 3. Unsupported field reported via `unsupported_for_sheet` is cleared before prompt compile
    // AND recorded in `not_followed` on completion.
    let excl_profiles = MockProfiles {
        named: ModelProfile {
            cannot: vec!["tone.formality".to_owned()],
            ..profiles.named.clone()
        },
        tiny: profiles.tiny.clone(),
    };
    let mut tone_order = make_order(json!({
        "topic": "Unsupported tone field",
        "rights": default_rights()
    }));
    tone_order.model = Some("no-seed-model".to_owned());
    tone_order
        .entries
        .insert("tone".to_owned(), "direct".to_owned());
    tone_order.approval =
        Some(world.grant_approval(tone_order.order, "0.50", Some("no-seed-model")));
    let ex3 = world.dir.join("exchange-unsupported");
    let cai3 = FileCai::new(&ex3, Wait::NowAnyTier);
    let mut env3 = world.env(&tone_order, &door);
    env3.approvals = &approvals;
    env3.models = Some(&cai3);
    env3.profiles = Some(&excl_profiles);
    assert_eq!(
        kit::run(&Outlines, &tone_order, &env3).unwrap_err().code,
        Code::Unavailable
    );
    let brief_path = cai3
        .request_path(&format!("{}.1", tone_order.order))
        .parent()
        .unwrap()
        .join("brief.txt");
    let brief_text = std::fs::read_to_string(brief_path).unwrap();
    assert!(
        !brief_text.contains("formality: neutral"),
        "unsupported tone.formality must be stripped from prompt"
    );
    for advice in ["Return JSON.", "Model profile", "no-seed-model", "Cannot:"] {
        assert!(!brief_text.contains(advice), "{advice}: {brief_text}");
    }
    let tone_reply = valid_model_reply_json();
    write_result(
        &ex3,
        tone_order.order,
        1,
        json!({
            "execution": "completed",
            "maker": "maker-a",
            "model": "no-seed-model",
            "session_id": "ses-3",
            "usage": { "cost": { "amount": "0.02", "currency": "USD" } },
            "output": {
                "path": "outline.json",
                "sha256": Digest::of(&tone_reply).hex(),
                "media_type": "application/json"
            }
        }),
        Some(("outline.json", &tone_reply)),
    );
    let tone_out = kit::run(&Outlines, &tone_order, &env3).unwrap();
    assert_eq!(tone_out.state, OrderState::Made, "{:?}", tone_out.reasons);
    assert!(
        tone_out
            .not_followed
            .iter()
            .any(|nf| nf.category == "tone" && nf.field == "formality"),
        "expected tone.formality in not_followed: {:?}",
        tone_out.not_followed
    );

    // 4. `cannot: ["outline.size"]` clears cdso size=[60,200] from prompt and leaves
    // `cdsq.outline.size` unproven so a valid 250-word model reply completes cleanly.
    let mut out_entries = Map::new();
    out_entries.insert(
        "outline".to_owned(),
        json!({
            "piece": "cdso",
            "commit": "4".repeat(40),
            "digest": Digest::of(b"cdso-60-200").as_str(),
            "asked": "tight",
            "resolved": "tight",
            "about": "Tight outline.",
            "state": "agreed",
            "fields": [
                { "id": "unit", "value": "words", "level": "tight", "about": "u" },
                { "id": "size", "value": [60, 200], "level": "tight", "about": "s" }
            ],
            "parts": [],
            "words": [],
            "examples": []
        }),
    );
    let door4 = FileDoor::new(world.dir.join("bundle4.json"));
    write_bundle_file(&world.dir.join("bundle4.json"), out_entries);
    let size_profiles = MockProfiles {
        named: ModelProfile {
            cannot: vec!["outline.size".to_owned()],
            ..profiles.named
        },
        tiny: profiles.tiny,
    };
    let mut size_order = make_order(json!({
        "topic": "Size cleared by sheet cannot",
        "rights": default_rights()
    }));
    size_order.model = Some("no-seed-model".to_owned());
    size_order
        .entries
        .insert("outline".to_owned(), "tight".to_owned());
    size_order.approval =
        Some(world.grant_approval(size_order.order, "0.50", Some("no-seed-model")));
    let ex4 = world.dir.join("exchange-size-cannot");
    let cai4 = FileCai::new(&ex4, Wait::NowAnyTier);
    let mut env4 = world.env(&size_order, &door4);
    env4.approvals = &approvals;
    env4.models = Some(&cai4);
    env4.profiles = Some(&size_profiles);
    assert_eq!(
        kit::run(&Outlines, &size_order, &env4).unwrap_err().code,
        Code::Unavailable
    );
    let brief4 = std::fs::read_to_string(
        cai4.request_path(&format!("{}.1", size_order.order))
            .parent()
            .unwrap()
            .join("brief.txt"),
    )
    .unwrap();
    assert!(!brief4.contains("Total size budget: 60..=200"));
    let reply_250 = serde_json::to_vec(&json!({
        "title": "Longer outline",
        "unit": "words",
        "parts": [
            { "id": "body", "about": "Expanded section", "level": 1, "size": 250 }
        ]
    }))
    .unwrap();
    write_result(
        &ex4,
        size_order.order,
        1,
        json!({
            "execution": "completed",
            "maker": "maker-a",
            "model": "no-seed-model",
            "session_id": "ses-4",
            "usage": { "cost": { "amount": "0.02", "currency": "USD" } },
            "output": {
                "path": "outline.json",
                "sha256": Digest::of(&reply_250).hex(),
                "media_type": "application/json"
            }
        }),
        Some(("outline.json", &reply_250)),
    );
    let out4 = kit::run(&Outlines, &size_order, &env4).unwrap();
    assert_eq!(out4.state, OrderState::Made, "{:?}", out4.reasons);
    assert!(
        out4.not_followed
            .iter()
            .any(|nf| nf.category == "outline" && nf.field == "size"),
        "expected outline.size in not_followed: {:?}",
        out4.not_followed
    );
    let chain4 = world
        .store
        .chain_of(out4.creations[0].creation, out4.creations[0].version)
        .unwrap()
        .unwrap();
    let checks4: Vec<_> = chain4
        .step
        .iter()
        .flat_map(|s| match s {
            cgs::chain::Step::Check { checks, .. } => checks.clone(),
            _ => Vec::new(),
        })
        .collect();
    assert!(
        !checks4
            .iter()
            .any(|c| c.check == "cdsq.outline.size" && c.passed),
        "cdsq.outline.size must stay unproven when excluded by sheet cannot"
    );
}

#[test]
fn prompting_rules_are_followed_by_code_and_named_instead_of_printed() {
    use cgs::kit::Generator;

    struct OneSheet(ModelProfile);
    impl Profiles for OneSheet {
        fn sheets(&self, kind: &str, _model: Option<&str>) -> cgs::Result<Vec<ModelProfile>> {
            Ok(if kind == "text-generation" {
                vec![self.0.clone()]
            } else {
                Vec::new()
            })
        }
    }

    assert_eq!(
        Outlines.prompting_rules(),
        [
            "skip-visible-cot",
            "no-raw-json-tool-calls",
            "separate-pre-tool-instructions",
            "no-fixed-length-targets",
            "supply-needed-context",
            "decompose-complex-tasks",
            "think-less-for-long-outputs",
        ]
    );

    let world = World::new("rules-not-printed");
    let bundle = world.dir.join("bundle.json");
    write_bundle_file(&bundle, Map::new());
    let door = FileDoor::new(&bundle);
    let cai = FileCai::new(world.dir.join("exchange"), Wait::NowAnyTier);
    let profiles = OneSheet(ModelProfile {
        model: "sheet-model".to_owned(),
        reader: "sheet-reader".to_owned(),
        kinds: vec!["text-generation".to_owned()],
        offered: true,
        revision: "sheet-revision".to_owned(),
        read: None,
        rules: vec![ProfileRule {
            id: "few-shot-consistent-format".to_owned(),
            text: "Include a few varied examples.".to_owned(),
            source: "https://docs.example/rules".to_owned(),
        }],
        limits: ProfileLimits::default(),
        cannot: vec!["mask".to_owned()],
    });
    let order = make_order(json!({ "topic": "Cache rollout", "rights": default_rights() }));
    let mut env = world.env(&order, &door);
    env.models = Some(&cai);
    env.profiles = Some(&profiles);
    assert_eq!(
        kit::run(&Outlines, &order, &env).unwrap_err().code,
        Code::Unavailable
    );

    let brief_path = cai
        .request_path(&format!("{}.1", order.order))
        .parent()
        .unwrap()
        .join("brief.txt");
    let brief = std::fs::read_to_string(brief_path).unwrap();
    for advice in [
        "Include a few varied examples.",
        "few-shot-consistent-format",
        "https://docs.example",
        "Model profile",
        "Cannot:",
        "mask",
        "sheet-model",
        "sheet-revision",
    ] {
        assert!(!brief.contains(advice), "{advice}: {brief}");
    }
}

#[test]
fn cai_order_without_tier_omits_tier_and_form_faults_retry_in_next_round() {
    use crate::common::FakeTextModel;
    use cgs::reason::{Cause, ReasonCode};

    let world = World::new("cai-answer-form");
    let bundle_path = world.dir.join("bundle.json");
    write_bundle_file(&bundle_path, Map::new());
    let door = FileDoor::new(&bundle_path);

    // 1. Order without tier omits `tier` from cai job-request.json (cai 0.3.1).
    let exchange = world.dir.join("ex-no-tier");
    let cai = FileCai::new(&exchange, Wait::NowAnyTier);
    let no_tier_order = make_order(json!({
        "topic": "No tier wish",
        "rights": default_rights()
    }));
    let err = world
        .run_with(&no_tier_order, &door, Some(&cai))
        .unwrap_err();
    assert_eq!(err.code, Code::Unavailable);
    let sent: Value = serde_json::from_slice(
        &std::fs::read(cai.request_path(&format!("{}.1", no_tier_order.order))).unwrap(),
    )
    .unwrap();
    assert_holds_caic("job-request", &sent);
    assert!(sent.get("tier").is_none(), "expected no tier: {sent}");

    // 2. Single string in `notes` (instead of a list) is coerced cleanly on round 1.
    let mut order_note = make_order(json!({
        "topic": "Note as text",
        "rights": default_rights()
    }));
    order_note.limits.rounds = Some(2);
    let note_model = FakeTextModel::new(vec![
        json!({
            "title": "Note as text",
            "parts": [
                {
                    "id": "only",
                    "about": "Explain why notes can arrive as a single string.",
                    "level": 1,
                    "size": 80,
                    "notes": "Keep example concrete."
                }
            ]
        })
        .to_string(),
    ]);
    let out_note = world
        .run_with(&order_note, &door, Some(&note_model))
        .unwrap();
    assert_eq!(out_note.state, OrderState::Made, "{:?}", out_note.reasons);
    assert_eq!(note_model.asked.borrow().len(), 1);
    let prompt_sent = &note_model.asked.borrow()[0].brief;
    assert!(prompt_sent.contains("Fields:"), "{prompt_sent}");
    assert!(prompt_sent.contains("Example:"), "{prompt_sent}");
    assert!(!prompt_sent.contains("Return a single JSON object (no surrounding prose) with keys:"));

    // 3. Bad JSON / wrong type in round 1 is a failed o.format check (Cause::Model) that retries
    // in round 2 and recovers cleanly.
    let mut order_retry = make_order(json!({
        "topic": "Retry form fault",
        "rights": default_rights()
    }));
    order_retry.limits.rounds = Some(2);
    let retry_model = FakeTextModel::new(vec![
        r#"{"title":"Broken","parts":[{"id":"only","about":"A","size":"eighty"}]}"#.to_owned(),
        format!(
            "Here is the fixed JSON:\n```json\n{}\n```",
            json!({
                "title": "Fixed",
                "parts": [
                    { "id": "only", "about": "Valid integer size.", "level": 1, "size": 80 }
                ]
            })
        ),
    ]);
    let out_retry = world
        .run_with(&order_retry, &door, Some(&retry_model))
        .unwrap();
    assert_eq!(out_retry.state, OrderState::Made, "{:?}", out_retry.reasons);
    let asked = retry_model.asked.borrow();
    assert_eq!(asked.len(), 2);
    assert!(
        asked[1].brief.contains("size"),
        "round 2 prompt must carry the form fault: {}",
        asked[1].brief
    );
    // The second try is shown the text the fault is about.
    assert!(
        asked[1]
            .brief
            .contains("<your_last_answer>\n{\"title\":\"Broken\",\"parts\":[{\"id\":\"only\""),
        "{}",
        asked[1].brief
    );

    // 4. Exhausted rounds after truncated JSON abandon with Format / Model (never Unavailable).
    let mut order_abandon = make_order(json!({
        "topic": "Truncated JSON",
        "rights": default_rights()
    }));
    order_abandon.limits.rounds = Some(1);
    let trunc_model = FakeTextModel::new(vec![r#"{"title":"Cut off"#.to_owned()]);
    let out_abandon = world
        .run_with(&order_abandon, &door, Some(&trunc_model))
        .unwrap();
    assert_eq!(out_abandon.state, OrderState::Abandoned);
    assert!(
        out_abandon
            .reasons
            .iter()
            .any(|r| r.code == ReasonCode::Format && r.cause == Cause::Model),
        "{:?}",
        out_abandon.reasons
    );
}
