//! Stateless suggestions for the offline fictional Login editor.
use super::*;

const LOWER: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const UPPER: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &[u8] = b"0123456789";
const SYMBOLS: &[u8] = b"!@#$%*-_+=?";
const ATTEMPTS: usize = 64;

// Original sample vocabulary. A full byte indexes this array without reduction.
const WORDS: [&str; 256] = [
    "acorn", "amber", "anchor", "apple", "apron", "arrow", "atlas", "autumn", "badge", "baker",
    "bamboo", "banana", "banner", "barrel", "basket", "beach", "beaver", "bell", "berry", "birch",
    "bird", "bloom", "blue", "boat", "book", "boots", "bottle", "bowl", "branch", "bread",
    "breeze", "brick", "bridge", "brook", "brush", "button", "cabin", "cake", "camel", "candle",
    "canoe", "canvas", "canyon", "carrot", "castle", "cedar", "chair", "cherry", "chest", "chip",
    "circle", "clay", "cliff", "clock", "cloud", "clover", "coast", "comet", "coral", "corn",
    "cotton", "crane", "creek", "crown", "cube", "cup", "daisy", "dance", "dawn", "deer", "delta",
    "desk", "door", "dove", "dragon", "drum", "dune", "eagle", "earth", "echo", "elbow", "elm",
    "ember", "engine", "fabric", "falcon", "farm", "feather", "fern", "field", "fig", "finch",
    "fire", "fish", "flag", "flame", "flower", "flute", "forest", "fork", "fox", "frame", "frost",
    "fruit", "garden", "gate", "gem", "ginger", "globe", "gold", "grape", "grass", "green",
    "grove", "guitar", "harbor", "hat", "hawk", "hazel", "hill", "honey", "horse", "house",
    "island", "jacket", "jazz", "jewel", "kite", "kiwi", "lake", "lamp", "land", "leaf", "lemon",
    "light", "lily", "lime", "lion", "loaf", "lock", "lotus", "maple", "marble", "meadow", "melon",
    "mint", "mirror", "moon", "moss", "mouse", "mug", "music", "nest", "night", "north", "nut",
    "oak", "ocean", "olive", "orange", "orchid", "otter", "owl", "panda", "paper", "park", "peach",
    "pearl", "pebble", "pencil", "pepper", "petal", "piano", "pine", "pink", "plane", "plum",
    "pond", "pool", "poppy", "porch", "pot", "puzzle", "rabbit", "radish", "rain", "raven", "reed",
    "ribbon", "river", "road", "rock", "rocket", "rope", "rose", "ruby", "saddle", "sail", "sand",
    "scarf", "sea", "seed", "shadow", "shell", "ship", "shoe", "silver", "sky", "slate", "snow",
    "soap", "socks", "song", "spoon", "spring", "star", "stone", "storm", "stream", "sugar",
    "summer", "sun", "swing", "table", "tent", "tiger", "toast", "tomato", "tower", "train",
    "tree", "tulip", "turtle", "valley", "vase", "velvet", "violet", "wagon", "walnut", "water",
    "wave", "wheat", "wheel", "willow", "wind", "window", "wing", "winter", "wolf", "wood", "wool",
    "world", "yard", "yellow", "zebra", "zipper",
];

#[derive(Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
enum Request<'a> {
    Password {
        session: &'a str,
        length: u8,
        digits: bool,
        symbols: bool,
    },
    Passphrase {
        session: &'a str,
        words: u8,
    },
}

impl DemoOwner {
    pub(super) fn generate_password(&self, body: &Value) -> Option<Value> {
        if !body.is_object() {
            return None;
        }
        let request = Request::deserialize(body).ok()?;
        let session = match request {
            Request::Password { session, .. } | Request::Passphrase { session, .. } => session,
        };
        let active = self.session.as_ref().filter(|s| s.token == session)?;
        self.vault.with_session(&active.permit, |_, _| ())?;
        generate(request, |bytes| getrandom::fill(bytes).ok()).map(Value::String)
    }
}

// Discard the incomplete high interval so each accepted index has the same
// number of preimages. The alphabet is always nonempty and smaller than 256.
fn sample_index(byte: u8, size: usize) -> Option<usize> {
    let n = usize::from(byte);
    (n < 256 - 256 % size).then_some(n % size)
}

fn generate(request: Request<'_>, mut fill: impl FnMut(&mut [u8]) -> Option<()>) -> Option<String> {
    match request {
        Request::Password {
            length,
            digits,
            symbols,
            ..
        } if (16..=64).contains(&length) => {
            let length = usize::from(length);
            let groups = [
                LOWER,
                UPPER,
                if digits { DIGITS } else { &[] },
                if symbols { SYMBOLS } else { &[] },
            ];
            let alphabet = groups.concat();
            // Reject whole candidates missing a required class. Forcing
            // individual positions would weight valid passwords unevenly.
            let mut random = [0_u8; 128];
            let mut candidate = Vec::with_capacity(length);
            for _ in 0..ATTEMPTS {
                fill(&mut random)?;
                candidate.clear();
                candidate.extend(
                    random
                        .iter()
                        .filter_map(|&byte| sample_index(byte, alphabet.len()))
                        .take(length)
                        .map(|index| alphabet[index]),
                );
                if candidate.len() == length
                    && groups.iter().all(|group| {
                        group.is_empty() || candidate.iter().any(|b| group.contains(b))
                    })
                {
                    return String::from_utf8(candidate).ok();
                }
            }
            None
        }
        Request::Passphrase { words, .. } if (10..=12).contains(&words) => {
            let mut random = [0_u8; 12];
            let indices = &mut random[..usize::from(words)];
            fill(indices)?;
            let mut phrase = String::new();
            for &index in indices.iter() {
                if !phrase.is_empty() {
                    phrase.push('-');
                }
                phrase.push_str(WORDS[usize::from(index)]);
            }
            Some(phrase)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn password(length: u8, digits: bool, symbols: bool) -> Request<'static> {
        Request::Password {
            session: "sample",
            length,
            digits,
            symbols,
        }
    }

    fn phrase(words: u8) -> Request<'static> {
        Request::Passphrase {
            session: "sample",
            words,
        }
    }

    #[test]
    fn accepted_byte_counts_match_for_each_alphabet_and_cover_all_outputs() {
        for digits in [false, true] {
            for symbols in [false, true] {
                let size =
                    52 + usize::from(digits) * DIGITS.len() + usize::from(symbols) * SYMBOLS.len();
                let mut counts = vec![0; size];
                for byte in 0..=255 {
                    if let Some(i) = sample_index(byte, size) {
                        counts[i] += 1;
                    }
                }
                assert!(counts.iter().all(|&n| n == 256 / size));
                for length in 16..=64 {
                    let text = generate(password(length, digits, symbols), |bytes| {
                        for (i, b) in bytes.iter_mut().enumerate() {
                            *b = [255, 0, 26, 52, 62][i % 5];
                        }
                        Some(())
                    })
                    .unwrap();
                    assert_eq!(text.len(), usize::from(length));
                    for (class, required) in [
                        (LOWER, true),
                        (UPPER, true),
                        (DIGITS, digits),
                        (SYMBOLS, symbols),
                    ] {
                        assert_eq!(text.bytes().any(|b| class.contains(&b)), required);
                    }
                    assert!(
                        text.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || SYMBOLS.contains(&b))
                    );
                }
            }
        }
    }

    #[test]
    fn words_use_each_byte_directly_allow_repetition_and_fit_the_editor() {
        assert!(WORDS.windows(2).all(|w| w[0] < w[1]));
        assert!(
            WORDS
                .iter()
                .all(|w| (3..=8).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_lowercase()))
        );
        for words in 10..=12 {
            for start in 0u8..=255 {
                let text = generate(phrase(words), |bytes| {
                    assert_eq!(bytes.len(), usize::from(words));
                    bytes.fill(start);
                    bytes[1] = start.wrapping_add(1);
                    Some(())
                })
                .unwrap();
                assert!(text.len() <= 128);
                assert_eq!(text.split('-').count(), usize::from(words));
                for (i, word) in text.split('-').enumerate() {
                    let index = if i == 1 { start.wrapping_add(1) } else { start };
                    assert!(word == WORDS[usize::from(index)]);
                }
            }
        }
    }

    #[test]
    fn invalid_bounds_never_request_entropy_and_failure_has_no_fallback() {
        for args in [
            password(15, true, true),
            password(65, true, true),
            phrase(9),
            phrase(13),
        ] {
            assert!(generate(args, |_| panic!("invalid bounds reached random source")).is_none());
        }
        for args in [password(24, true, true), phrase(10)] {
            assert!(generate(args, |_| None).is_none());
        }
        for invalid in [0, 255] {
            let mut calls = 0;
            let result = generate(password(24, true, true), |bytes| {
                calls += 1;
                bytes.fill(invalid);
                Some(())
            });
            assert!(result.is_none());
            assert_eq!(calls, ATTEMPTS);
        }
        let mut calls = 0;
        let result = generate(password(16, true, true), |bytes| {
            calls += 1;
            bytes.fill(0);
            bytes[1] = 26;
            bytes[2] = 52;
            if calls == 2 {
                bytes[15] = 62;
            }
            Some(())
        });
        assert!(result.is_some());
        assert_eq!(calls, 2);
    }

    #[test]
    fn strict_requests_are_scoped_to_the_session_and_do_not_accept_seed_or_draft_data() {
        let mut owner = DemoOwner::default();
        let session = owner.unlock().unwrap()["session"].clone();
        let request = json!({"session":session,"mode":"passphrase","words":10});
        let result = owner.generate_password(&request).unwrap();
        assert!(result.as_str().is_some_and(|s| s.split('-').count() == 10));
        for invalid in [
            json!([session, "passphrase", 10]),
            json!({"session":session,"mode":"other","words":10}),
            json!({"session":session,"mode":"passphrase","words":10.5}),
            json!({"session":session,"mode":"passphrase","words":10,"length":24}),
            json!({"session":session,"mode":"password","length":24,"digits":true}),
            json!({"session":session,"mode":"password","length":24,"digits":"yes","symbols":true}),
            json!({"session":session,"mode":"password","length":24,"digits":true,"symbols":false,"words":10}),
        ] {
            assert!(owner.generate_password(&invalid).is_none());
        }
        for key in [
            "seed", "title", "password", "username", "alphabet", "wordlist", "session",
        ] {
            let mut invalid = request.clone();
            invalid[key] = json!("rejected");
            assert!(owner.generate_password(&invalid).is_none());
        }
    }
}
