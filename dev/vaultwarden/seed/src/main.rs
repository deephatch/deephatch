//! Disposable, standalone fixture subprocess. Never link into the client.
#![forbid(unsafe_code)]

use bitwarden_crypto::{
    Decryptable, EncString, HashPurpose, Kdf, KeyStore, MasterKey, PrimitiveEncryptable,
    key_slot_ids,
};
use serde_json::{Value, json};
use std::io::IsTerminal;
use zeroize::Zeroizing;
key_slot_ids! {
    #[symmetric]
    pub(crate) enum FixtureSymmetric { #[local] Local(LocalId), }
    #[private]
    pub(crate) enum FixturePrivate { #[local] Local(LocalId), }
    #[signing]
    pub(crate) enum FixtureSigning { #[local] Local(LocalId), }
    pub(crate) FixtureKeyIds => FixtureSymmetric, FixturePrivate, FixtureSigning;
}
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    assert!(!std::io::stdin().is_terminal() && !std::io::stdout().is_terminal());
    let mut req: Value = serde_json::from_reader(std::io::stdin().lock()).unwrap();
    let Value::String(password) = req["password"].take() else {
        panic!()
    };
    let pwd = Zeroizing::new(password);
    let email = "roundtrip@deephatch.test";
    let mk = MasterKey::derive(
        &pwd,
        email,
        &Kdf::PBKDF2 {
            iterations: 600000.try_into().unwrap(),
        },
    )
    .unwrap();
    let hash = mk.derive_master_key_hash(pwd.as_bytes(), HashPurpose::ServerAuthorization);
    match req["op"].as_str().unwrap() {
        "register" => {
            let (key, wrapped) = mk.make_user_key().unwrap();
            let pair = key.make_key_pair().unwrap();
            print!(
                "{}",
                json!({"email":email, "masterPasswordHash":hash, "userSymmetricKey":wrapped.to_string(), "userAsymmetricKeys":{"publicKey":pair.public,"encryptedPrivateKey":pair.private.to_string()}, "kdf":0, "kdfIterations":600000})
            );
        }
        "login" => print!("{}", json!(hash)),
        op => {
            let store: KeyStore<FixtureKeyIds> = KeyStore::default();
            let mut ctx = store.context();
            let wrapped = EncString::parse_strict(req["wrapped"].as_str().unwrap()).unwrap();
            let user = ctx.add_local_symmetric_key(mk.decrypt_user_key(wrapped).unwrap());
            let mut out = Vec::new();
            for item in req["items"].as_array().unwrap() {
                if op == "encrypt" {
                    let item_key = ctx.generate_symmetric_key();
                    let wrap = ctx.wrap_symmetric_key(user, item_key).unwrap();
                    let mut enc = |field: &str| {
                        let value: EncString = item[field]
                            .as_str()
                            .unwrap()
                            .encrypt(&mut ctx, item_key)
                            .unwrap();
                        value.to_string()
                    };
                    let mut cipher = json!({"name":enc("title"),"key":wrap.to_string(),"favorite":false,"reprompt":0});
                    match item["kind"].as_str().unwrap() {
                        "secure_note" => {
                            cipher["type"] = json!(2);
                            cipher["secureNote"] = json!({"type":0});
                            cipher["notes"] = json!(enc("notes"));
                        }
                        "card" => {
                            cipher["type"] = json!(3);
                            cipher["card"] = json!({});
                        }
                        "identity" => {
                            cipher["type"] = json!(4);
                            cipher["identity"] = json!({});
                        }
                        _ => panic!(),
                    }
                    out.push(cipher)
                } else {
                    assert_eq!(op, "decrypt");
                    let wrapped = EncString::parse_strict(item["key"].as_str().unwrap()).unwrap();
                    let key = ctx.unwrap_symmetric_key(user, &wrapped).unwrap();
                    let mut dec = |field: &str| -> String {
                        let value = EncString::parse_strict(item[field].as_str().unwrap()).unwrap();
                        value.decrypt(&mut ctx, key).unwrap()
                    };
                    out.push(json!({"title":dec("name"),"notes":if item["notes"].is_null(){None}else{Some(dec("notes"))}}));
                }
            }
            print!("{}", json!(out));
        }
    }
}
