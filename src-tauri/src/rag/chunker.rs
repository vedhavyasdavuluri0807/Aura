use crate::rag::parsers::ParsedSegment;

#[derive(Debug, Clone)]
pub struct TextChunk {
    pub chunk_index: usize,
    pub content: String,
    pub page: Option<u32>,
    pub section: Option<String>,
    pub token_count: usize,
}

/// Split parsed segments into overlapping chunks while preserving page and section citations.
pub fn chunk_segments(
    segments: &[ParsedSegment],
    chunk_size: usize,
    chunk_overlap: usize,
) -> Vec<TextChunk> {
    let target = chunk_size.clamp(200, 4000);
    let overlap = chunk_overlap.min(target / 2);

    let mut chunks = Vec::new();
    let mut index = 0usize;

    for seg in segments {
        let text = seg.text.trim();
        if text.is_empty() {
            continue;
        }

        if text.len() <= target {
            chunks.push(TextChunk {
                chunk_index: index,
                content: text.to_string(),
                page: seg.page,
                section: seg.section.clone(),
                token_count: estimate_tokens(text),
            });
            index += 1;
            continue;
        }

        // Split using char indices safely for UTF-8 text
        let chars: Vec<char> = text.chars().collect();
        let total = chars.len();
        let mut start = 0usize;

        while start < total {
            let mut end = (start + target).min(total);

            // Try to snap to a natural boundary (paragraph, sentence, whitespace) in last 25%
            if end < total {
                let search_floor = start + (target * 3 / 4);
                let mut best = None;

                // Prefer double newline, then newline, then sentence end, then space
                for &sep in &['\n', '.', '!', '?', ' '] {
                    for pos in (search_floor..end).rev() {
                        if chars[pos] == sep {
                            best = Some(pos + 1);
                            break;
                        }
                    }
                    if best.is_some() {
                        break;
                    }
                }
                if let Some(b) = best {
                    if b > start {
                        end = b;
                    }
                }
            }

            let slice: String = chars[start..end].iter().collect();
            let trimmed = slice.trim().to_string();
            if !trimmed.is_empty() {
                chunks.push(TextChunk {
                    chunk_index: index,
                    content: trimmed.clone(),
                    page: seg.page,
                    section: seg.section.clone(),
                    token_count: estimate_tokens(&trimmed),
                });
                index += 1;
            }

            if end >= total {
                break;
            }

            let next_start = end.saturating_sub(overlap);
            start = if next_start <= start { end } else { next_start };
        }
    }

    chunks
}

pub fn estimate_tokens(text: &str) -> usize {
    ((text.len() as f32) / 4.0).ceil() as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_long_segment_with_overlap_and_preserves_metadata() {
        let seg = ParsedSegment {
            text: "Local AI keeps private documents completely offline. ".repeat(40),
            page: Some(3),
            section: Some("Page 3".to_string()),
        };
        let chunks = chunk_segments(&[seg], 350, 60);
        assert!(chunks.len() > 2);
        assert!(chunks.iter().all(|c| c.page == Some(3)));
        assert!(chunks.iter().all(|c| c.section.as_deref() == Some("Page 3")));
        assert_eq!(chunks[0].chunk_index, 0);
        assert_eq!(chunks[1].chunk_index, 1);
    }

    #[test]
    fn handles_utf8_characters_safely() {
        let seg = ParsedSegment {
            text: "Aura supports résumé, naïve, 日本語, and em—dashes. ".repeat(30),
            page: None,
            section: Some("UTF-8".to_string()),
        };
        let chunks = chunk_segments(&[seg], 240, 40);
        assert!(!chunks.is_empty());
    }
}
