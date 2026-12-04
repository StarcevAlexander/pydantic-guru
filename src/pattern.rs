use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use regex::Regex;

fn cache() -> &'static Mutex<HashMap<String, Arc<Regex>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<Regex>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Wildcard match: star spans any run, question mark one char.
pub fn matches(text: &str, pattern: &str) -> bool {
    let cached = cache()
        .lock()
        .ok()
        .and_then(|map| map.get(pattern).cloned());
    let compiled = match cached {
        Some(compiled) => compiled,
        None => match Regex::new(pattern) {
            Ok(compiled) => {
                let compiled = Arc::new(compiled);
                if let Ok(mut map) = cache().lock() {
                    map.insert(pattern.to_string(), compiled.clone());
                }
                compiled
            }
            Err(_) => return false,
        },
    };
    compiled.is_match(text)
}
