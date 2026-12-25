use super::*;

const CASES: &[(&str, &[&str])] = &[
    ("sample_document", &["Format", "Description"]),
    ("sample_api_credential", &["Service", "Scope", "Token"]),
    (
        "sample_bank_account",
        &["Institution", "Account number", "Routing number"],
    ),
    ("sample_crypto_wallet", &["Wallet", "Network"]),
    ("sample_database", &["Host", "Username", "Password"]),
    (
        "sample_driver_license",
        &["Holder", "Region", "License number"],
    ),
    (
        "sample_email_account",
        &["Address", "Incoming server", "Outgoing server"],
    ),
    ("sample_medical_record", &["Provider", "Record type"]),
    ("sample_membership", &["Organization", "Level", "Member ID"]),
    (
        "sample_outdoor_license",
        &["Permit type", "Region", "Permit number"],
    ),
    (
        "sample_passport",
        &["Holder", "Issuing country", "Passport number"],
    ),
    ("sample_reward_program", &["Program", "Tier", "Member ID"]),
    ("sample_ssh_key", &["Purpose", "Host"]),
    ("sample_server", &["Host", "Username", "Password"]),
    (
        "sample_social_security_number",
        &["Name", "Issuing agency", "Identifier"],
    ),
    (
        "sample_software_license",
        &["Product", "Edition", "License key"],
    ),
    (
        "sample_wireless_router",
        &["Network", "Network password", "Admin password"],
    ),
];

fn invoke(owner: &mut DemoOwner, name: &str, body: Value) -> Option<Value> {
    Command::parse(name)?.run(owner, &InvokeBody::Json(body), true)
}

#[test]
fn structured_samples_round_trip_with_exact_labels_and_single_use_edits() {
    for &(kind, labels) in CASES {
        let mut owner = DemoOwner {
            document_ready: true,
            ..Default::default()
        };
        let opened = owner.unlock().unwrap();
        let session = opened["session"].as_str().unwrap();
        let values: Vec<_> = (0..labels.len())
            .map(|i| format!(" example-{i} "))
            .collect();
        let record = json!({"kind":kind,"values":values});
        let create = json!({"session":session,"title":" Practice ","record":record});
        let id = invoke(&mut owner, "demo_create_record", create.clone()).expect(kind);
        let id = id.as_str().unwrap();
        let item = json!({"session":session,"id":id});
        assert_eq!(owner.search(session, "example-").unwrap(), json!([]));
        assert_eq!(
            owner.search(session, "practice").unwrap(),
            json!([{"title":"Practice","id":id,"kind":kind}])
        );
        assert!(owner.reveal(session, id).is_none());
        assert!(invoke(&mut owner, "demo_begin_edit", item.clone()).is_none());
        owner.select(session, id).unwrap();
        let detail = owner.reveal(session, id).unwrap();
        assert_eq!(detail["kind"], kind);
        let expected: Vec<_> = labels
            .iter()
            .zip(&values)
            .map(|(label, value)| json!({"label":label,"value":value}))
            .collect();
        assert_eq!(detail["fields"], json!(expected));
        let draft = invoke(&mut owner, "demo_begin_edit", item.clone()).unwrap();
        assert_eq!(draft["record"], record);
        let mut update = json!({"session":session,"id":id,"revision":draft["revision"],"title":"Changed","record":record});
        // A different category with the same field count is still a type change.
        let other = CASES
            .iter()
            .filter(|(k, l)| *k != kind && l.len() == labels.len())
            .min_by_key(|(_, l)| *l != labels)
            .unwrap();
        update["record"]["kind"] = json!(other.0);
        assert!(invoke(&mut owner, "demo_update_item", update.clone()).is_none());
        update["record"]["kind"] = json!(kind);
        assert!(invoke(&mut owner, "demo_update_item", update.clone()).is_none());
        update["revision"] =
            invoke(&mut owner, "demo_begin_edit", item.clone()).unwrap()["revision"].clone();
        update["record"]["values"][0] = json!("é".repeat(64));
        assert_eq!(
            invoke(&mut owner, "demo_update_item", update.clone()).unwrap(),
            id
        );
        assert!(owner.reveal(session, id).is_none());
        owner.search(session, "Changed").unwrap();
        owner.select(session, id).unwrap();
        let draft = invoke(&mut owner, "demo_begin_edit", item.clone()).unwrap();
        assert_eq!(draft["record"], update["record"]);
        let mut delete =
            json!({"session":session,"id":id,"revision":draft["revision"],"confirm":false});
        assert!(invoke(&mut owner, "demo_delete_item", delete.clone()).is_none());
        delete["confirm"] = json!(true);
        delete["revision"] =
            invoke(&mut owner, "demo_begin_edit", item).unwrap()["revision"].clone();
        assert_eq!(
            invoke(&mut owner, "demo_delete_item", delete),
            Some(Value::Null)
        );
        assert_eq!(owner.search(session, "Changed").unwrap(), json!([]));
        let id = invoke(&mut owner, "demo_create_record", create.clone()).unwrap();
        owner.lock();
        let next = owner.unlock().unwrap();
        let next = next["session"].as_str().unwrap();
        assert!(invoke(&mut owner, "demo_create_record", create).is_none());
        assert_eq!(owner.search(next, "Practice").unwrap(), json!([]));
        assert!(owner.select(next, id.as_str().unwrap()).is_none());
    }
}

#[test]
fn structured_samples_reject_ambiguous_and_invalid_input() {
    let mut owner = DemoOwner {
        document_ready: true,
        ..Default::default()
    };
    let session = owner.unlock().unwrap()["session"].clone();
    let valid = json!({"kind":"sample_document","values":["one","two"]});
    for malformed in [
        json!([session, "Invalid", valid]),
        json!({"session":session,"title":"Invalid","record":valid,"extra":"unsupported"}),
        json!({"session":session,"title":" ","record":valid}),
        json!({"session":session,"title":"é".repeat(65),"record":valid}),
    ] {
        assert!(invoke(&mut owner, "demo_create_record", malformed).is_none());
    }
    let mut reject = |record: Value| {
        let body = json!({"session":session,"title":"Invalid","record":record});
        assert!(invoke(&mut owner, "demo_create_record", body).is_none());
    };
    for kind in [
        "sample_unknown",
        "sample_custom",
        "sample_login",
        "sample_password",
        "sample_Document",
        "document",
        "sample_document ",
    ] {
        reject(json!({"kind":kind,"values":["one","two"]}));
    }
    for &(kind, labels) in CASES {
        let fields = vec!["example"; labels.len()];
        reject(json!([kind, fields]));
        reject(json!({"kind":kind}));
        reject(json!({"kind":kind,"values":"example"}));
        reject(json!({"kind":kind,"values":fields,"extra":"unsupported"}));
        reject(json!({"kind":kind,"values":vec!["example";labels.len()-1]}));
        reject(json!({"kind":kind,"values":vec!["example";labels.len()+1]}));
        for index in 0..labels.len() {
            for bad in [
                json!(null),
                json!(1),
                json!(" "),
                json!("a\nb"),
                json!("é".repeat(65)),
            ] {
                let mut record = json!({"kind":kind,"values":fields});
                record["values"][index] = bad;
                reject(record);
            }
        }
    }
}
