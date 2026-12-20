use sha2::{Digest, Sha256};
use std::collections::HashSet;

pub const LOCAL_EMBED_MODEL_ID: &str = "aura-local-embed-v1";
pub const LOCAL_EMBED_DIMS: usize = 384;

const STOPWORDS: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "but", "by", "for", "from", "had", "has", "have",
    "he", "her", "his", "if", "in", "into", "is", "it", "its", "of", "on", "or", "she", "that",
    "the", "their", "there", "these", "this", "to", "was", "were", "will", "with", "would",
    "what", "when", "where", "which", "who", "how", "about", "does", "did", "can", "could",
];

pub fn hash_text(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.trim().as_bytes());
    hex::encode(hasher.finalize())
}

/// Tokenize text into normalized lowercase alphanumeric tokens (preserving acronyms and numbers).
pub fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty() && t.len() >= 2)
        .filter(|t| !STOPWORDS.contains(t))
        .map(|s| s.to_string())
        .collect()
}

/// Deterministic FNV-1a 64-bit hash for stable cross-run feature hashing.
fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn add_feature(vec: &mut [f32], feature: &str, weight: f32) {
    let h = fnv1a_64(feature.as_bytes());
    let dims = vec.len();
    let idx1 = (h as usize) % dims;
    let sign1 = if (h >> 63) == 0 { 1.0 } else { -1.0 };
    vec[idx1] += sign1 * weight;

    // Second projection reduces collision variance
    let h2 = fnv1a_64(&h.to_le_bytes());
    let idx2 = (h2 as usize) % dims;
    let sign2 = if (h2 >> 63) == 0 { 1.0 } else { -1.0 };
    vec[idx2] += sign2 * (weight * 0.5);
}

/// Generate a pure-Rust offline L2-normalized dense embedding (384-dim) combining:
/// - unigram tokens (strongest weight, sublinear TF)
/// - adjacent token bigrams (phrase semantics)
/// - character 3-4 grams (morphological/fuzzy similarity & typo tolerance)
pub fn embed_local(text: &str) -> Vec<f32> {
    let mut vec = vec![0.0f32; LOCAL_EMBED_DIMS];
    let tokens = tokenize(text);
    if tokens.is_empty() {
        return vec;
    }

    // Count term frequencies
    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for t in &tokens {
        *counts.entry(t.as_str()).or_insert(0) += 1;
    }

    for (tok, tf) in counts {
        let w = 1.0 + (tf as f32).ln();
        add_feature(&mut vec, &format!("u:{}", tok), w * 1.4);

        // Simple stem-like prefix for light morphological matching (e.g. indexing/indexed/index)
        if tok.len() >= 5 {
            add_feature(&mut vec, &format!("p:{}", &tok[..4.min(tok.len())]), w * 0.55);
        }

        // Character trigrams
        let chars: Vec<char> = tok.chars().collect();
        if chars.len() >= 3 {
            for window in chars.windows(3) {
                let tri: String = window.iter().collect();
                add_feature(&mut vec, &format!("c:{}", tri), w * 0.35);
            }
        }
    }

    // Bigrams for phrase matching
    for pair in tokens.windows(2) {
        add_feature(&mut vec, &format!("b:{}_{}", pair[0], pair[1]), 0.85);
    }

    l2_normalize(&mut vec);
    vec
}

pub fn l2_normalize(vec: &mut [f32]) {
    let norm: f32 = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 1e-8 {
        for v in vec.iter_mut() {
            *v /= norm;
        }
    }
}

pub fn vector_to_bytes(vec: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vec.len() * 4);
    for &f in vec {
        out.extend_from_slice(&f.to_le_bytes());
    }
    out
}

pub fn bytes_to_vector(bytes: &[u8]) -> Vec<f32> {
    let count = bytes.len() / 4;
    let mut out = Vec::with_capacity(count);
    for chunk in bytes.chunks_exact(4) {
        out.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    out
}

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let mut dot = 0.0f32;
    let mut na = 0.0f32;
    let mut nb = 0.0f32;
    for (x, y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    let denom = na.sqrt() * nb.sqrt();
    if denom < 1e-8 {
        0.0
    } else {
        (dot / denom).clamp(-1.0, 1.0)
    }
}

/// Hybrid score combining dense vector cosine similarity with normalized lexical term coverage.
pub fn hybrid_score(query: &str, query_vec: &[f32], doc_text: &str, doc_vec: &[f32]) -> f32 {
    let dense = cosine_similarity(query_vec, doc_vec).max(0.0);

    let q_tokens: HashSet<String> = tokenize(query).into_iter().collect();
    if q_tokens.is_empty() {
        return dense;
    }

    let d_tokens: HashSet<String> = tokenize(doc_text).into_iter().collect();
    let overlap = q_tokens.iter().filter(|t| d_tokens.contains(*t)).count();
    let lexical = (overlap as f32) / (q_tokens.len() as f32);

    // Weighted blend (70% semantic vector, 30% exact keyword recall)
    (dense * 0.70 + lexical * 0.30).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn similar_texts_score_higher_than_unrelated_texts() {
        let q = "how does Aura keep documents private locally";
        let rel = "Aura indexes PDF and DOCX documents on disk with zero uploads and strict local privacy.";
        let unrl = "The chocolate cake recipe requires two cups of flour and baking soda at 180 degrees.";

        let qv = embed_local(q);
        let rv = embed_local(rel);
        let uv = embed_local(unrl);

        let s_rel = hybrid_score(q, &qv, rel, &rv);
        let s_unrl = hybrid_score(q, &qv, unrl, &uv);
        assert!(s_rel > s_unrl, "Expected {} > {}", s_rel, s_unrl);
    }

    #[test]
    fn vector_byte_serialization_roundtrips() {
        let mut v = vec![0.1, -0.5, 0.9, 1.25];
        l2_normalize(&mut v);
        let bytes = vector_to_bytes(&v);
        let decoded = bytes_to_vector(&bytes);
        assert_eq!(v.len(), decoded.len());
        for (a, b) in v.iter().zip(decoded.iter()) {
            assert!((a - b).abs() < 1e-6);
        }
    }
}
