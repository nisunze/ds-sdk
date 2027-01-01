//! The door's id grammar.

/// A segment: `[a-z0-9][a-z0-9_-]*`.
pub fn is_segment(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() || first.is_ascii_digit() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// One or more segments joined by `.`.
pub fn is_dotted(s: &str) -> bool {
    s.split('.').all(is_segment)
}

/// A command id: two or more segments joined by `.`.
pub fn is_command_id(s: &str) -> bool {
    s.contains('.') && is_dotted(s)
}

/// The namespace of a command id: its first segment.
pub fn namespace(command: &str) -> &str {
    command.split('.').next().unwrap_or(command)
}

/// A registry key: `<registry>:<id>`.
pub fn is_registry_key(s: &str) -> bool {
    match s.split_once(':') {
        Some((registry, id)) => is_segment(registry) && is_dotted(id),
        None => false,
    }
}

/// A refusal code or a property name: `[a-z][a-z0-9_]*`.
pub fn is_snake(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// A named read set identifier: `[a-z][a-z0-9_.-]*`, no trailing dot, no
/// consecutive dots, and at most [`crate::READ_SET_NAME_LIMIT`] bytes.
pub fn is_read_set_name(s: &str) -> bool {
    if s.is_empty()
        || s.len() > crate::READ_SET_NAME_LIMIT
        || s.ends_with('.')
        || s.contains("..")
    {
        return false;
    }
    let mut bytes = s.bytes();
    if !matches!(bytes.next(), Some(b'a'..=b'z')) {
        return false;
    }
    bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.'))
}

/// Exact length of a core-allocated opaque model identifier (`[A-Za-z0-9]{20}`).
pub const OPAQUE_MODEL_ID_LEN: usize = 20;

/// Base62 alphabet (`A-Z`, `a-z`, `0-9`) for core-allocated opaque model identifiers.
pub const OPAQUE_MODEL_ID_ALPHABET: &[u8; 62] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// Whether `s` is a canonical 20-character opaque base62 model identifier (`[A-Za-z0-9]{20}`).
///
/// Legacy readable model keys remain valid document keys via [`is_segment`] / store key rules;
/// newly allocated model identifiers follow this opaque grammar with zero name derivation.
pub fn is_opaque_model_id(s: &str) -> bool {
    s.len() == OPAQUE_MODEL_ID_LEN && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Allocates one unbiased 20-character opaque base62 model identifier from random bytes supplied
/// by `draw`. Uses rejection sampling (`byte < 248`, exact multiple `4 * 62`) so every alphabet
/// character has uniform probability with zero modulo bias and zero name/timestamp input.
pub fn opaque_model_id_with(mut draw: impl FnMut(usize) -> Vec<u8>) -> Option<String> {
    const MAX_UNBIASED: u8 = 248;
    const CHUNK: usize = 32;
    let mut out = String::with_capacity(OPAQUE_MODEL_ID_LEN);
    for _ in 0..16 {
        let bytes = draw(CHUNK);
        if bytes.is_empty() {
            return None;
        }
        for byte in bytes {
            if byte < MAX_UNBIASED {
                out.push(OPAQUE_MODEL_ID_ALPHABET[(byte % 62) as usize] as char);
                if out.len() == OPAQUE_MODEL_ID_LEN {
                    return Some(out);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod opaque_id_tests {
    use super::*;

    #[test]
    fn opaque_model_id_grammar_accepts_exact_20_alnum_and_rejects_non_opaque() {
        assert!(is_opaque_model_id("AbCdEfGhIj0123456789"));
        assert!(!is_opaque_model_id("AbCdEfGhIj012345678"));
        assert!(!is_opaque_model_id("AbCdEfGhIj01234567890"));
        assert!(!is_opaque_model_id("grid-123456789012345"));
        assert!(!is_opaque_model_id("legacy_site_alpha_01"));
        assert!(!is_opaque_model_id("AbCdEfGhIj 123456789"));
    }

    #[test]
    fn opaque_model_id_allocator_uses_unbiased_rejection_sampling() {
        let mut calls = 0usize;
        let id = opaque_model_id_with(|n| {
            calls += 1;
            // Include biased bytes >= 248 alongside valid bytes to prove rejection sampling.
            (0..n)
                .map(|i| if i % 4 == 0 { 250u8 } else { ((i + calls * 7) % 248) as u8 })
                .collect()
        })
        .expect("allocated opaque id");
        assert!(is_opaque_model_id(&id), "got {id:?}");
        assert_eq!(opaque_model_id_with(|_| Vec::new()), None);
        assert_eq!(opaque_model_id_with(|n| vec![255u8; n]), None);
    }
}
