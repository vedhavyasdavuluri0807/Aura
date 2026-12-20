use crate::error::{AuraError, AuraResult};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

const GGUF_MAGIC: &[u8; 4] = b"GGUF";
const MAX_STRING_LEN: usize = 16 * 1024 * 1024;
const MAX_ARRAY_SCAN: u64 = 1024 * 1024;

#[derive(Debug, Clone)]
pub struct GgufMetadata {
    pub version: u32,
    pub name: String,
    pub architecture: String,
    pub quantization: String,
    pub context_length: u32,
    pub embedding_length: Option<u32>,
    pub parameter_count: Option<String>,
    pub file_size: u64,
    pub estimated_ram_bytes: u64,
    pub is_embedding: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
enum KvValue {
    U8(u8),
    I8(i8),
    U16(u16),
    I16(i16),
    U32(u32),
    I32(i32),
    U64(u64),
    I64(i64),
    F32(f32),
    F64(f64),
    Bool(bool),
    String(String),
    ArraySkipped,
}

fn read_u8<R: Read>(r: &mut R) -> AuraResult<u8> {
    let mut b = [0u8; 1];
    r.read_exact(&mut b)?;
    Ok(b[0])
}
fn read_u16<R: Read>(r: &mut R) -> AuraResult<u16> {
    let mut b = [0u8; 2];
    r.read_exact(&mut b)?;
    Ok(u16::from_le_bytes(b))
}
fn read_u32<R: Read>(r: &mut R) -> AuraResult<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}
fn read_u64<R: Read>(r: &mut R) -> AuraResult<u64> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b)?;
    Ok(u64::from_le_bytes(b))
}

fn read_gguf_string<R: Read>(r: &mut R) -> AuraResult<String> {
    let len = read_u64(r)? as usize;
    if len > MAX_STRING_LEN {
        return Err(AuraError::InvalidModel(format!(
            "GGUF string length {} exceeds safety limit.",
            len
        )));
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn skip_gguf_value<R: Read + Seek>(r: &mut R, vtype: u32) -> AuraResult<()> {
    match vtype {
        0 | 1 | 7 => {
            r.seek(SeekFrom::Current(1))?;
        }
        2 | 3 => {
            r.seek(SeekFrom::Current(2))?;
        }
        4 | 5 | 6 => {
            r.seek(SeekFrom::Current(4))?;
        }
        10 | 11 | 12 => {
            r.seek(SeekFrom::Current(8))?;
        }
        8 => {
            let len = read_u64(r)?;
            if len as usize > MAX_STRING_LEN {
                return Err(AuraError::InvalidModel("Invalid GGUF string length.".to_string()));
            }
            r.seek(SeekFrom::Current(len as i64))?;
        }
        9 => {
            let elem_type = read_u32(r)?;
            let count = read_u64(r)?;
            if count > MAX_ARRAY_SCAN {
                return Err(AuraError::InvalidModel(
                    "GGUF metadata array exceeds safe parsing limit.".to_string(),
                ));
            }
            match elem_type {
                0 | 1 | 7 => {
                    r.seek(SeekFrom::Current(count as i64))?;
                }
                2 | 3 => {
                    r.seek(SeekFrom::Current((count * 2) as i64))?;
                }
                4 | 5 | 6 => {
                    r.seek(SeekFrom::Current((count * 4) as i64))?;
                }
                10 | 11 | 12 => {
                    r.seek(SeekFrom::Current((count * 8) as i64))?;
                }
                _ => {
                    for _ in 0..count {
                        skip_gguf_value(r, elem_type)?;
                    }
                }
            }
        }
        other => {
            return Err(AuraError::InvalidModel(format!(
                "Unsupported GGUF metadata value type: {}",
                other
            )));
        }
    }
    Ok(())
}

fn read_gguf_value<R: Read + Seek>(r: &mut R, vtype: u32) -> AuraResult<KvValue> {
    Ok(match vtype {
        0 => KvValue::U8(read_u8(r)?),
        1 => KvValue::I8(read_u8(r)? as i8),
        2 => KvValue::U16(read_u16(r)?),
        3 => KvValue::I16(read_u16(r)? as i16),
        4 => KvValue::U32(read_u32(r)?),
        5 => KvValue::I32(read_u32(r)? as i32),
        6 => KvValue::F32(f32::from_bits(read_u32(r)?)),
        7 => KvValue::Bool(read_u8(r)? != 0),
        8 => KvValue::String(read_gguf_string(r)?),
        9 => {
            skip_gguf_value(r, 9)?;
            KvValue::ArraySkipped
        }
        10 => KvValue::U64(read_u64(r)?),
        11 => KvValue::I64(read_u64(r)? as i64),
        12 => KvValue::F64(f64::from_bits(read_u64(r)?)),
        other => {
            return Err(AuraError::InvalidModel(format!(
                "Unknown GGUF metadata value type: {}",
                other
            )));
        }
    })
}

fn kv_as_u32(v: &KvValue) -> Option<u32> {
    match v {
        KvValue::U8(n) => Some(*n as u32),
        KvValue::U16(n) => Some(*n as u32),
        KvValue::U32(n) => Some(*n),
        KvValue::I32(n) if *n >= 0 => Some(*n as u32),
        KvValue::U64(n) if *n <= u32::MAX as u64 => Some(*n as u32),
        KvValue::I64(n) if *n >= 0 && *n <= u32::MAX as i64 => Some(*n as u32),
        _ => None,
    }
}

fn kv_as_str(v: &KvValue) -> Option<&str> {
    match v {
        KvValue::String(s) => Some(s.as_str()),
        _ => None,
    }
}

fn file_type_to_quant(ft: u32) -> &'static str {
    match ft {
        0 => "F32",
        1 => "F16",
        2 => "Q4_0",
        3 => "Q4_1",
        7 => "Q8_0",
        8 => "Q5_0",
        9 => "Q5_1",
        10 => "Q2_K",
        11 => "Q3_K_S",
        12 => "Q3_K_M",
        13 => "Q3_K_L",
        14 => "Q4_K_S",
        15 => "Q4_K_M",
        16 => "Q5_K_S",
        17 => "Q5_K_M",
        18 => "Q6_K",
        19 => "IQ2_XXS",
        20 => "IQ2_XS",
        21 => "Q2_K_S",
        22 => "IQ3_XS",
        23 => "IQ3_XXS",
        24 => "IQ1_S",
        25 => "IQ4_NL",
        26 => "IQ3_S",
        27 => "IQ3_M",
        28 => "IQ2_S",
        29 => "IQ2_M",
        30 => "IQ4_XS",
        31 => "IQ1_M",
        32 => "BF16",
        _ => "Unknown",
    }
}

pub fn infer_quant_from_filename(filename: &str) -> String {
    let upper = filename.to_ascii_uppercase();
    let candidates = [
        "IQ4_XS", "IQ4_NL", "IQ3_XXS", "IQ3_XS", "IQ3_S", "IQ3_M", "IQ2_XXS", "IQ2_XS", "IQ2_S",
        "IQ2_M", "IQ1_S", "IQ1_M", "Q8_0", "Q6_K", "Q5_K_M", "Q5_K_S", "Q5_1", "Q5_0", "Q4_K_M",
        "Q4_K_S", "Q4_1", "Q4_0", "Q3_K_L", "Q3_K_M", "Q3_K_S", "Q2_K_S", "Q2_K", "BF16", "F16",
        "F32",
    ];
    for c in candidates {
        if upper.contains(c) {
            return c.to_string();
        }
    }
    "Unknown".to_string()
}

pub fn parse_gguf_metadata(path: &Path) -> AuraResult<GgufMetadata> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "gguf" {
        return Err(AuraError::InvalidModel(
            "Only .gguf model files are supported.".to_string(),
        ));
    }

    let file = File::open(path)?;
    let file_size = file.metadata()?.len();
    if file_size < 24 {
        return Err(AuraError::InvalidModel(
            "File is too small to be a valid GGUF model.".to_string(),
        ));
    }

    let mut reader = BufReader::new(file);
    let mut magic = [0u8; 4];
    reader.read_exact(&mut magic)?;
    if &magic != GGUF_MAGIC {
        return Err(AuraError::InvalidModel(
            "Invalid GGUF header magic. The file may be corrupted or not a GGUF model.".to_string(),
        ));
    }

    let version = read_u32(&mut reader)?;
    if !(2..=3).contains(&version) {
        return Err(AuraError::InvalidModel(format!(
            "Unsupported GGUF format version: {}.",
            version
        )));
    }

    let _tensor_count = read_u64(&mut reader)?;
    let kv_count = read_u64(&mut reader)?;

    let mut kvs: HashMap<String, KvValue> = HashMap::new();
    // Cap metadata entries to avoid pathological files
    let read_limit = kv_count.min(4096);
    for _ in 0..read_limit {
        let key = read_gguf_string(&mut reader)?;
        let vtype = read_u32(&mut reader)?;
        // Only store scalar/string values we care about; skip large arrays quickly
        let keep = matches!(
            key.as_str(),
            "general.name"
                | "general.architecture"
                | "general.file_type"
                | "general.size_label"
                | "general.quantization_version"
        ) || key.ends_with(".context_length")
            || key.ends_with(".embedding_length");

        if keep {
            let val = read_gguf_value(&mut reader, vtype)?;
            kvs.insert(key, val);
        } else {
            skip_gguf_value(&mut reader, vtype)?;
        }
    }

    let fallback_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Local Model")
        .to_string();

    let name = kvs
        .get("general.name")
        .and_then(kv_as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback_name.clone());

    let architecture = kvs
        .get("general.architecture")
        .and_then(kv_as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string());

    let quant_from_header = kvs
        .get("general.file_type")
        .and_then(kv_as_u32)
        .map(file_type_to_quant)
        .filter(|q| *q != "Unknown")
        .map(|s| s.to_string());

    let filename_str = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    let quantization = quant_from_header.unwrap_or_else(|| infer_quant_from_filename(filename_str));

    let ctx_key = format!("{}.context_length", architecture);
    let context_length = kvs
        .get(&ctx_key)
        .and_then(kv_as_u32)
        .or_else(|| {
            kvs.iter()
                .find(|(k, _)| k.ends_with(".context_length"))
                .and_then(|(_, v)| kv_as_u32(v))
        })
        .unwrap_or(4096);

    let emb_key = format!("{}.embedding_length", architecture);
    let embedding_length = kvs
        .get(&emb_key)
        .and_then(kv_as_u32)
        .or_else(|| {
            kvs.iter()
                .find(|(k, _)| k.ends_with(".embedding_length"))
                .and_then(|(_, v)| kv_as_u32(v))
        });

    let parameter_count = kvs
        .get("general.size_label")
        .and_then(kv_as_str)
        .map(|s| s.to_string());

    let lower_name = format!("{} {}", name, filename_str).to_ascii_lowercase();
    let lower_arch = architecture.to_ascii_lowercase();
    let is_embedding = lower_arch.contains("bert")
        || lower_arch.contains("nomic")
        || lower_arch.contains("bge")
        || lower_name.contains("embed")
        || lower_name.contains("bge-");

    // Conservative RAM estimate: weights * 1.15 + ~256 MB runtime & default KV overhead
    let estimated_ram_bytes = ((file_size as f64) * 1.15) as u64 + 256 * 1024 * 1024;

    Ok(GgufMetadata {
        version,
        name,
        architecture,
        quantization,
        context_length,
        embedding_length,
        parameter_count,
        file_size,
        estimated_ram_bytes,
        is_embedding,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;

    fn write_string(buf: &mut Vec<u8>, s: &str) {
        buf.extend_from_slice(&(s.len() as u64).to_le_bytes());
        buf.extend_from_slice(s.as_bytes());
    }

    #[test]
    fn parses_synthetic_gguf_v3_header() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("tiny-model-Q4_K_M.gguf");

        let mut data = Vec::new();
        data.extend_from_slice(b"GGUF");
        data.extend_from_slice(&3u32.to_le_bytes()); // version
        data.extend_from_slice(&1u64.to_le_bytes()); // tensor_count
        data.extend_from_slice(&4u64.to_le_bytes()); // kv_count

        write_string(&mut data, "general.name");
        data.extend_from_slice(&8u32.to_le_bytes());
        write_string(&mut data, "Aura Test Model");

        write_string(&mut data, "general.architecture");
        data.extend_from_slice(&8u32.to_le_bytes());
        write_string(&mut data, "llama");

        write_string(&mut data, "general.file_type");
        data.extend_from_slice(&4u32.to_le_bytes());
        data.extend_from_slice(&15u32.to_le_bytes()); // Q4_K_M

        write_string(&mut data, "llama.context_length");
        data.extend_from_slice(&4u32.to_le_bytes());
        data.extend_from_slice(&8192u32.to_le_bytes());

        let mut f = File::create(&path).unwrap();
        f.write_all(&data).unwrap();

        let meta = parse_gguf_metadata(&path).unwrap();
        assert_eq!(meta.version, 3);
        assert_eq!(meta.name, "Aura Test Model");
        assert_eq!(meta.architecture, "llama");
        assert_eq!(meta.quantization, "Q4_K_M");
        assert_eq!(meta.context_length, 8192);
        assert!(!meta.is_embedding);
    }

    #[test]
    fn rejects_invalid_gguf_magic() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("fake.gguf");
        std::fs::write(&path, b"NOT_A_GGUF_FILE_AT_ALL_123456").unwrap();
        assert!(parse_gguf_metadata(&path).is_err());
    }
}
