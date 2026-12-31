use bitwarden_core::key_management::MasterPasswordUnlockData;
use bitwarden_crypto::{EncString, KeyStore, PrimitiveEncryptable};
use deephatch_prelogin::{
    fixture_login::{FixtureUnlock, PASSWORD_TOKEN_URL, decode_fixture_login},
    vaultwarden_loopback_fixture::{
        PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, decode_fixture_prelogin,
    },
};
use serde_json::{Value, json};

use crate::sdk::{FixtureKeyIds, sdk_kdf};

pub const DATASET: &str = include_str!("../../../dev/vaultwarden/synthetic-dataset.json");
pub const PASSWORD: &str = "offline-collection-passphrase-never-registered";
const ITERATIONS: u32 = 615_000;

pub fn fixture_with_details(data: &Value, logins: bool) -> (FixtureUnlock, Value) {
    let dataset: Vec<Value> =
        serde_json::from_str(DATASET).unwrap_or_else(|_| panic!("invalid synthetic dataset"));
    let prelogin = decode_fixture_prelogin(
        PASSWORD_PRELOGIN_URL,
        ROUNDTRIP_ACCOUNT,
        br#"{"salt":null,"kdfSettings":{"kdfType":0,"iterations":615000}}"#,
    )
    .expect("synthetic prelogin");
    let kdf = sdk_kdf((0, ITERATIONS, None, None)).expect("fixture KDF");
    let store: KeyStore<FixtureKeyIds> = KeyStore::default();
    let mut context = store.context();
    let user_key = context.generate_symmetric_key();
    let unlock =
        MasterPasswordUnlockData::derive(PASSWORD, &kdf, ROUNDTRIP_ACCOUNT, user_key, &context)
            .expect("SDK fixture unlock");
    let wrapped = unlock.master_key_wrapped_user_key.to_string();
    let token = json!({
        "access_token": "offline-placeholder",
        "refresh_token": "offline-placeholder",
        "expires_in": 7199,
        "token_type": "Bearer",
        "scope": "api offline_access",
        "ForcePasswordReset": false,
        "MasterPasswordPolicy": {"Object": "masterPasswordPolicy"},
        "UserDecryptionOptions": {
            "HasMasterPassword": true,
            "Object": "userDecryptionOptions",
            "MasterPasswordUnlock": {
                "Kdf": {"KdfType": 0, "Iterations": ITERATIONS, "Memory": null, "Parallelism": null},
                "Salt": ROUNDTRIP_ACCOUNT,
                "MasterKeyWrappedUserKey": wrapped
            }
        }
    });
    let unlock = decode_fixture_login(
        PASSWORD_TOKEN_URL,
        ROUNDTRIP_ACCOUNT,
        &prelogin,
        &serde_json::to_vec(&token).unwrap(),
    )
    .expect("valid fixture response");
    let mut ciphers: Vec<_> = dataset
        .iter()
        .enumerate()
        .map(|(position, item)| {
            let (key, item_key) = if position % 2 == 0 {
                let key = context.generate_symmetric_key();
                let wrapped = context.wrap_symmetric_key(user_key, key).expect("item key");
                (key, Some(wrapped.to_string()))
            } else {
                (user_key, None)
            };
            let title: EncString = item["title"]
                .as_str()
                .unwrap()
                .encrypt(&mut context, key)
                .unwrap_or_else(|_| panic!("SDK failed to encrypt the fixture title"));
            let mut cipher = json!({
                "object": "cipherDetails", "id": item["id"], "name": title.to_string(),
                "organizationId": null, "folderId": null, "deletedDate": null,
                "reprompt": 0, "key": item_key, "attachments": null, "collectionIds": []
            });
            match item["kind"].as_str().unwrap() {
                "secure_note" => {
                    let notes: EncString = item["notes"]
                        .as_str()
                        .unwrap()
                        .encrypt(&mut context, key)
                        .unwrap_or_else(|_| panic!("SDK failed to encrypt the fixture note body"));
                    cipher["type"] = json!(2);
                    cipher["notes"] = json!(notes.to_string());
                    cipher["secureNote"] = json!({"type": 0});
                }
                name @ ("card" | "identity") => {
                    cipher["type"] = json!(if name == "card" { 3 } else { 4 });
                    cipher[name] = json!({});
                    for (field, value) in data[name].as_object().unwrap() {
                        if value.is_null() {
                            cipher[name][field] = Value::Null;
                            continue;
                        }
                        let encrypted: EncString = value
                            .as_str()
                            .unwrap()
                            .encrypt(&mut context, key)
                            .expect("encrypt field");
                        cipher[name][field] = json!(encrypted.to_string());
                    }
                }
                _ => panic!("unsupported synthetic dataset kind"),
            }
            cipher
        })
        .collect();
    if logins {
        for (id, alias, password) in [
            ("one", "first-user", "  first-secret  "),
            ("two", "second-user", "second-secret"),
        ] {
            let (key, wrapped) = if id == "one" {
                let key = context.generate_symmetric_key();
                (
                    key,
                    Some(
                        context
                            .wrap_symmetric_key(user_key, key)
                            .unwrap()
                            .to_string(),
                    ),
                )
            } else {
                (user_key, None)
            };
            let mut encrypt = |text: &str| {
                let value: EncString = text
                    .encrypt(&mut context, key)
                    .unwrap_or_else(|_| panic!("fixture encryption failed"));
                value.to_string()
            };
            let uri = encrypt("https://example.invalid/site");
            ciphers.push(json!({
                "object":"cipherDetails","id":id,"name":encrypt("Duplicate login"),"type":1,
                "organizationId":null,"deletedDate":null,"reprompt":0,"attachments":null,"collectionIds":[],
                "key":wrapped,"notes":null,"fields":null,"passwordHistory":null,
                "secureNote":null,"card":null,"identity":null,"sshKey":null,"bankAccount":null,"driversLicense":null,"passport":null,
                "folderId":null,"archivedDate":null,"favorite":false,"organizationUseTotp":true,
                "edit":true,"viewPassword":true,"permissions":{"delete":true,"restore":true},
                "login":{"uri":uri,"uris":[{"uri":uri,"match":null}],"username":encrypt(alias),"password":encrypt(password),
                    "totp":null,"fido2Credentials":[]}
            }));
        }
    }
    let body = json!({
        "object": "sync",
        "profile": {"object": "profile", "email": ROUNDTRIP_ACCOUNT, "organizations": []},
        "folders": [], "collections": [], "policies": [], "policiesNew": [],
        "domains": null, "sends": [], "userDecryption": {"masterPasswordUnlock": null},
        "ciphers": ciphers
    });
    (unlock, body)
}
