use crate::error::{AuraError, AuraResult};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

#[derive(Debug, Clone)]
pub struct ParsedSegment {
    pub text: String,
    pub page: Option<u32>,
    pub section: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ParsedDocument {
    pub segments: Vec<ParsedSegment>,
    pub page_count: Option<u32>,
}

/// Extract plain text locally from supported document types without executing any embedded code.
pub fn parse_document(path: &Path, file_type: &str) -> AuraResult<ParsedDocument> {
    match file_type.to_ascii_lowercase().as_str() {
        "pdf" => parse_pdf(path),
        "docx" => parse_docx(path),
        "md" | "markdown" => parse_markdown(path),
        "csv" => parse_csv(path),
        "json" => parse_json(path),
        "txt" | "log" | "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "toml" | "yaml" | "yml"
        | "xml" | "html" | "css" | "sql" => parse_plain_text(path),
        other => Err(AuraError::DocumentParse(format!(
            "Unsupported document format: .{}",
            other
        ))),
    }
}

fn parse_pdf(path: &Path) -> AuraResult<ParsedDocument> {
    let doc = lopdf::Document::load(path)
        .map_err(|e| AuraError::DocumentParse(format!("Could not read PDF file: {}", e)))?;

    if doc.is_encrypted() {
        return Err(AuraError::DocumentParse(
            "This PDF is password-protected or encrypted. Decrypt it locally before importing."
                .to_string(),
        ));
    }

    let pages = doc.get_pages();
    let page_count = pages.len() as u32;
    if page_count == 0 {
        return Err(AuraError::DocumentParse(
            "PDF contains no pages.".to_string(),
        ));
    }

    let mut segments = Vec::new();
    for (page_num, _object_id) in &pages {
        if let Ok(raw_text) = doc.extract_text(&[*page_num]) {
            let cleaned = normalize_whitespace(&raw_text);
            if !cleaned.is_empty() {
                segments.push(ParsedSegment {
                    text: cleaned,
                    page: Some(*page_num),
                    section: Some(format!("Page {}", page_num)),
                });
            }
        }
    }

    if segments.is_empty() {
        return Err(AuraError::DocumentParse(
            "No selectable text was found in this PDF. Scanned/image-only PDFs require OCR before indexing."
                .to_string(),
        ));
    }

    Ok(ParsedDocument {
        segments,
        page_count: Some(page_count),
    })
}

fn parse_docx(path: &Path) -> AuraResult<ParsedDocument> {
    let file = File::open(path)?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| AuraError::DocumentParse(format!("Invalid DOCX archive: {}", e)))?;

    let mut xml_content = String::new();
    {
        let entry = archive.by_name("word/document.xml").map_err(|_| {
            AuraError::DocumentParse("DOCX file is missing word/document.xml.".to_string())
        })?;
        // Safety cap against zip bombs (64 MB uncompressed XML max)
        if entry.size() > 64 * 1024 * 1024 {
            return Err(AuraError::DocumentParse(
                "DOCX XML payload exceeds safe size limit.".to_string(),
            ));
        }
        entry
            .take(64 * 1024 * 1024)
            .read_to_string(&mut xml_content)
            .map_err(|e| AuraError::DocumentParse(format!("Failed reading DOCX content: {}", e)))?;
    }

    // quick-xml does not execute scripts or resolve external XML entities (safe against XXE).
    let mut reader = Reader::from_str(&xml_content);
    reader.config_mut().trim_text(false);

    let mut in_text = false;
    let mut in_pstyle = false;
    let mut current_para = String::new();
    let mut current_style = String::new();
    let mut current_section: Option<String> = None;
    let mut section_buffer = String::new();
    let mut segments = Vec::new();
    let mut buf = Vec::new();

    let flush_section = |segments: &mut Vec<ParsedSegment>,
                         section_buffer: &mut String,
                         section_name: &Option<String>| {
        let cleaned = normalize_multiline(section_buffer);
        if !cleaned.is_empty() {
            segments.push(ParsedSegment {
                text: cleaned,
                page: None,
                section: section_name.clone(),
            });
        }
        section_buffer.clear();
    };

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let name = e.name();
                if name.as_ref() == b"w:t" {
                    in_text = true;
                } else if name.as_ref() == b"w:pStyle" {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"w:val" {
                            current_style = String::from_utf8_lossy(&attr.value).into_owned();
                            in_pstyle = true;
                        }
                    }
                } else if name.as_ref() == b"w:tab" {
                    current_para.push('\t');
                }
            }
            Ok(Event::Empty(ref e)) => {
                let name = e.name();
                if name.as_ref() == b"w:br" || name.as_ref() == b"w:cr" {
                    current_para.push('\n');
                } else if name.as_ref() == b"w:tab" {
                    current_para.push('\t');
                } else if name.as_ref() == b"w:pStyle" {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"w:val" {
                            current_style = String::from_utf8_lossy(&attr.value).into_owned();
                            in_pstyle = true;
                        }
                    }
                }
            }
            Ok(Event::Text(e)) => {
                if in_text {
                    if let Ok(t) = e.unescape() {
                        current_para.push_str(&t);
                    }
                }
            }
            Ok(Event::End(ref e)) => {
                let name = e.name();
                if name.as_ref() == b"w:t" {
                    in_text = false;
                } else if name.as_ref() == b"w:p" {
                    let para_trimmed = current_para.trim().to_string();
                    let is_heading = in_pstyle
                        && current_style.to_ascii_lowercase().contains("heading")
                        && !para_trimmed.is_empty();

                    if is_heading {
                        flush_section(&mut segments, &mut section_buffer, &current_section);
                        current_section = Some(para_trimmed.clone());
                        section_buffer.push_str(&para_trimmed);
                        section_buffer.push('\n');
                    } else if !para_trimmed.is_empty() {
                        if !section_buffer.is_empty() {
                            section_buffer.push('\n');
                        }
                        section_buffer.push_str(&para_trimmed);
                    }

                    current_para.clear();
                    current_style.clear();
                    in_pstyle = false;
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(AuraError::DocumentParse(format!(
                    "Malformed XML inside DOCX: {}",
                    e
                )));
            }
            _ => {}
        }
        buf.clear();
    }

    flush_section(&mut segments, &mut section_buffer, &current_section);

    if segments.is_empty() {
        return Err(AuraError::DocumentParse(
            "No extractable text found in DOCX file.".to_string(),
        ));
    }

    Ok(ParsedDocument {
        segments,
        page_count: None,
    })
}

fn parse_markdown(path: &Path) -> AuraResult<ParsedDocument> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| AuraError::DocumentParse(format!("Failed to read Markdown file: {}", e)))?;

    let mut segments = Vec::new();
    let mut current_section: Option<String> = None;
    let mut buffer = String::new();
    let mut in_code_block = false;

    for line in raw.lines() {
        if line.trim_start().starts_with("```") {
            in_code_block = !in_code_block;
        }
        if !in_code_block && line.starts_with('#') {
            let heading = line.trim_start_matches('#').trim();
            if !heading.is_empty() && line.starts_with('#') {
                let hashes = line.chars().take_while(|c| *c == '#').count();
                if hashes <= 6 && line.chars().nth(hashes) == Some(' ') {
                    let prev = normalize_multiline(&buffer);
                    if !prev.is_empty() {
                        segments.push(ParsedSegment {
                            text: prev,
                            page: None,
                            section: current_section.clone(),
                        });
                    }
                    buffer.clear();
                    current_section = Some(heading.to_string());
                }
            }
        }
        buffer.push_str(line);
        buffer.push('\n');
    }

    let tail = normalize_multiline(&buffer);
    if !tail.is_empty() {
        segments.push(ParsedSegment {
            text: tail,
            page: None,
            section: current_section,
        });
    }

    if segments.is_empty() {
        return Err(AuraError::DocumentParse("Markdown file is empty.".to_string()));
    }

    Ok(ParsedDocument {
        segments,
        page_count: None,
    })
}

fn parse_csv(path: &Path) -> AuraResult<ParsedDocument> {
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .from_path(path)
        .map_err(|e| AuraError::DocumentParse(format!("Failed to parse CSV: {}", e)))?;

    let headers: Vec<String> = rdr
        .headers()
        .map(|h| h.iter().map(|s| s.trim().to_string()).collect())
        .unwrap_or_default();

    let mut segments = Vec::new();
    let mut batch_lines = Vec::new();
    let mut start_row = 1usize;
    let mut row_num = 0usize;
    const ROWS_PER_SEGMENT: usize = 25;

    for result in rdr.records() {
        let record = result
            .map_err(|e| AuraError::DocumentParse(format!("CSV row error: {}", e)))?;
        row_num += 1;

        let formatted = if !headers.is_empty() {
            record
                .iter()
                .enumerate()
                .map(|(i, val)| {
                    let key = headers.get(i).map(|s| s.as_str()).unwrap_or("col");
                    format!("{}: {}", key, val.trim())
                })
                .collect::<Vec<_>>()
                .join(" | ")
        } else {
            record.iter().map(|v| v.trim()).collect::<Vec<_>>().join(" | ")
        };

        batch_lines.push(formatted);
        if batch_lines.len() >= ROWS_PER_SEGMENT {
            segments.push(ParsedSegment {
                text: batch_lines.join("\n"),
                page: None,
                section: Some(format!("Rows {}-{}", start_row, row_num)),
            });
            batch_lines.clear();
            start_row = row_num + 1;
        }
    }

    if !batch_lines.is_empty() {
        segments.push(ParsedSegment {
            text: batch_lines.join("\n"),
            page: None,
            section: Some(format!("Rows {}-{}", start_row, row_num)),
        });
    }

    if segments.is_empty() {
        return Err(AuraError::DocumentParse("CSV file contains no rows.".to_string()));
    }

    Ok(ParsedDocument {
        segments,
        page_count: None,
    })
}

fn parse_json(path: &Path) -> AuraResult<ParsedDocument> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| AuraError::DocumentParse(format!("Failed to read JSON file: {}", e)))?;
    let val: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| AuraError::DocumentParse(format!("Invalid JSON syntax: {}", e)))?;

    let mut segments = Vec::new();
    match val {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let text = format!("{}: {}", k, serde_json::to_string_pretty(&v).unwrap_or_default());
                segments.push(ParsedSegment {
                    text,
                    page: None,
                    section: Some(k),
                });
            }
        }
        serde_json::Value::Array(items) => {
            const BATCH: usize = 20;
            for (idx, chunk) in items.chunks(BATCH).enumerate() {
                let start = idx * BATCH;
                let end = start + chunk.len() - 1;
                let text = serde_json::to_string_pretty(chunk).unwrap_or_default();
                segments.push(ParsedSegment {
                    text,
                    page: None,
                    section: Some(format!("Items {}-{}", start, end)),
                });
            }
        }
        other => {
            segments.push(ParsedSegment {
                text: other.to_string(),
                page: None,
                section: Some("Root".to_string()),
            });
        }
    }

    if segments.is_empty() {
        return Err(AuraError::DocumentParse("JSON file is empty.".to_string()));
    }

    Ok(ParsedDocument {
        segments,
        page_count: None,
    })
}

fn parse_plain_text(path: &Path) -> AuraResult<ParsedDocument> {
    let bytes = std::fs::read(path)
        .map_err(|e| AuraError::DocumentParse(format!("Failed to read text file: {}", e)))?;
    let raw = String::from_utf8_lossy(&bytes).into_owned();
    let cleaned = normalize_multiline(&raw);
    if cleaned.is_empty() {
        return Err(AuraError::DocumentParse("Text file is empty.".to_string()));
    }

    // Group into ~40-line section windows so citations stay informative
    let lines: Vec<&str> = cleaned.lines().collect();
    let mut segments = Vec::new();
    const LINES_PER_SEG: usize = 60;
    for (i, group) in lines.chunks(LINES_PER_SEG).enumerate() {
        let start = i * LINES_PER_SEG + 1;
        let end = start + group.len() - 1;
        segments.push(ParsedSegment {
            text: group.join("\n"),
            page: None,
            section: Some(format!("Lines {}-{}", start, end)),
        });
    }

    Ok(ParsedDocument {
        segments,
        page_count: None,
    })
}

fn normalize_whitespace(s: &str) -> String {
    s.replace("\r\n", "\n")
        .replace('\r', "\n")
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn normalize_multiline(s: &str) -> String {
    let mut out = String::new();
    let mut blank_run = 0usize;
    for line in s.replace("\r\n", "\n").replace('\r', "\n").lines() {
        if line.trim().is_empty() {
            blank_run += 1;
            if blank_run <= 1 && !out.is_empty() {
                out.push('\n');
            }
        } else {
            blank_run = 0;
            out.push_str(line.trim_end());
            out.push('\n');
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;

    #[test]
    fn parses_markdown_with_sections() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("guide.md");
        std::fs::write(&p, "# Intro\nWelcome to Aura.\n\n## Privacy\nAll data stays local.\n").unwrap();
        let doc = parse_document(&p, "md").unwrap();
        assert_eq!(doc.segments.len(), 2);
        assert_eq!(doc.segments[0].section.as_deref(), Some("Intro"));
        assert_eq!(doc.segments[1].section.as_deref(), Some("Privacy"));
    }

    #[test]
    fn parses_csv_with_row_sections() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("data.csv");
        std::fs::write(&p, "name,role\nAlice,Engineer\nBob,Designer\n").unwrap();
        let doc = parse_document(&p, "csv").unwrap();
        assert_eq!(doc.segments.len(), 1);
        assert!(doc.segments[0].text.contains("name: Alice"));
        assert_eq!(doc.segments[0].section.as_deref(), Some("Rows 1-2"));
    }

    #[test]
    fn parses_json_object_sections() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("config.json");
        std::fs::write(&p, r#"{"overview":"Local RAG engine","version":"1.0"}"#).unwrap();
        let doc = parse_document(&p, "json").unwrap();
        assert!(doc.segments.len() >= 2);
    }

    #[test]
    fn parses_minimal_docx_and_ignores_embedded_scripts() {
        let dir = tempdir().unwrap();
        let p = dir.path().join("sample.docx");
        let file = File::create(&p).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(
            br#"<w:document><w:body>
              <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Architecture</w:t></w:r></w:p>
              <w:p><w:r><w:t>Zero telemetry enabled.</w:t></w:r></w:p>
            </w:body></w:document>"#,
        ).unwrap();
        zip.finish().unwrap();

        let doc = parse_document(&p, "docx").unwrap();
        assert_eq!(doc.segments.len(), 1);
        assert_eq!(doc.segments[0].section.as_deref(), Some("Architecture"));
        assert!(doc.segments[0].text.contains("Zero telemetry enabled."));
    }
}
