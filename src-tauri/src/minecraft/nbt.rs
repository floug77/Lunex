
use crate::error::{AppError, Result};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub enum NbtValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(String),
    List(Vec<NbtValue>),
    Compound(BTreeMap<String, NbtValue>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

impl NbtValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            NbtValue::String(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            NbtValue::Byte(value) => Some(*value as i64),
            NbtValue::Short(value) => Some(*value as i64),
            NbtValue::Int(value) => Some(*value as i64),
            NbtValue::Long(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_compound(&self) -> Option<&BTreeMap<String, NbtValue>> {
        match self {
            NbtValue::Compound(map) => Some(map),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&Vec<NbtValue>> {
        match self {
            NbtValue::List(list) => Some(list),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&NbtValue> {
        self.as_compound()?.get(key)
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key)?.as_str()
    }

    pub fn get_i64(&self, key: &str) -> Option<i64> {
        self.get(key)?.as_i64()
    }

    pub fn compound(entries: impl IntoIterator<Item = (impl Into<String>, NbtValue)>) -> NbtValue {
        NbtValue::Compound(
            entries
                .into_iter()
                .map(|(key, value)| (key.into(), value))
                .collect(),
        )
    }
}

const TAG_END: u8 = 0;
const TAG_BYTE: u8 = 1;
const TAG_SHORT: u8 = 2;
const TAG_INT: u8 = 3;
const TAG_LONG: u8 = 4;
const TAG_FLOAT: u8 = 5;
const TAG_DOUBLE: u8 = 6;
const TAG_BYTE_ARRAY: u8 = 7;
const TAG_STRING: u8 = 8;
const TAG_LIST: u8 = 9;
const TAG_COMPOUND: u8 = 10;
const TAG_INT_ARRAY: u8 = 11;
const TAG_LONG_ARRAY: u8 = 12;

fn read_u8(cursor: &mut Cursor<&[u8]>) -> Result<u8> {
    let mut byte = [0u8; 1];
    cursor.read_exact(&mut byte)?;
    Ok(byte[0])
}

fn read_bytes(cursor: &mut Cursor<&[u8]>, length: usize) -> Result<Vec<u8>> {
    let mut buffer = vec![0u8; length];
    cursor.read_exact(&mut buffer)?;
    Ok(buffer)
}

fn read_u16(cursor: &mut Cursor<&[u8]>) -> Result<u16> {
    let bytes = read_bytes(cursor, 2)?;
    Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_i16(cursor: &mut Cursor<&[u8]>) -> Result<i16> {
    Ok(read_u16(cursor)? as i16)
}

fn read_i32(cursor: &mut Cursor<&[u8]>) -> Result<i32> {
    let bytes = read_bytes(cursor, 4)?;
    Ok(i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_i64(cursor: &mut Cursor<&[u8]>) -> Result<i64> {
    let bytes = read_bytes(cursor, 8)?;
    Ok(i64::from_be_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]))
}

fn read_string(cursor: &mut Cursor<&[u8]>) -> Result<String> {
    let length = read_u16(cursor)? as usize;
    let bytes = read_bytes(cursor, length)?;
    String::from_utf8(bytes)
        .map_err(|e| AppError::new("nbt", format!("Некорректная строка в NBT: {e}")))
}

fn read_payload(cursor: &mut Cursor<&[u8]>, tag: u8) -> Result<NbtValue> {
    match tag {
        TAG_BYTE => Ok(NbtValue::Byte(read_u8(cursor)? as i8)),
        TAG_SHORT => Ok(NbtValue::Short(read_i16(cursor)?)),
        TAG_INT => Ok(NbtValue::Int(read_i32(cursor)?)),
        TAG_LONG => Ok(NbtValue::Long(read_i64(cursor)?)),
        TAG_FLOAT => {
            let value = read_i32(cursor)?;
            Ok(NbtValue::Float(f32::from_bits(value as u32)))
        }
        TAG_DOUBLE => {
            let value = read_i64(cursor)?;
            Ok(NbtValue::Double(f64::from_bits(value as u64)))
        }
        TAG_BYTE_ARRAY => {
            let length = read_i32(cursor)?.max(0) as usize;
            Ok(NbtValue::ByteArray(read_bytes(cursor, length)?))
        }
        TAG_STRING => Ok(NbtValue::String(read_string(cursor)?)),
        TAG_LIST => {
            let element_type = read_u8(cursor)?;
            let length = read_i32(cursor)?.max(0) as usize;
            let mut items = Vec::with_capacity(length.min(10_000));
            for _ in 0..length {
                items.push(read_payload(cursor, element_type)?);
            }
            Ok(NbtValue::List(items))
        }
        TAG_COMPOUND => {
            let mut map = BTreeMap::new();
            loop {
                let child_type = read_u8(cursor)?;
                if child_type == TAG_END {
                    break;
                }
                let name = read_string(cursor)?;
                let value = read_payload(cursor, child_type)?;
                map.insert(name, value);
            }
            Ok(NbtValue::Compound(map))
        }
        TAG_INT_ARRAY => {
            let length = read_i32(cursor)?.max(0) as usize;
            let mut items = Vec::with_capacity(length.min(100_000));
            for _ in 0..length {
                items.push(read_i32(cursor)?);
            }
            Ok(NbtValue::IntArray(items))
        }
        TAG_LONG_ARRAY => {
            let length = read_i32(cursor)?.max(0) as usize;
            let mut items = Vec::with_capacity(length.min(100_000));
            for _ in 0..length {
                items.push(read_i64(cursor)?);
            }
            Ok(NbtValue::LongArray(items))
        }
        other => Err(AppError::new(
            "nbt",
            format!("Неизвестный тип NBT-тега: {other}"),
        )),
    }
}

pub fn read_nbt_file(path: &Path) -> Result<NbtValue> {
    let file = std::fs::File::open(path)
        .map_err(|e| AppError::io(format!("Не удалось открыть {}", path.display()), e))?;
    let mut decoder = flate2::read::GzDecoder::new(file);
    let mut bytes = Vec::new();
    decoder.read_to_end(&mut bytes).map_err(|e| {
        AppError::new(
            "nbt",
            format!("Файл {} не является gzip-архивом: {e}", path.display()),
        )
    })?;
    read_nbt_bytes(&bytes)
}

pub fn read_nbt_bytes(bytes: &[u8]) -> Result<NbtValue> {
    let mut cursor = Cursor::new(bytes);
    let tag = read_u8(&mut cursor)?;
    if tag == TAG_END {
        return Ok(NbtValue::Compound(BTreeMap::new()));
    }
    let _name = read_string(&mut cursor)?;
    read_payload(&mut cursor, tag)
}

fn write_string(out: &mut Vec<u8>, value: &str) -> Result<()> {
    let bytes = value.as_bytes();
    if bytes.len() > u16::MAX as usize {
        return Err(AppError::new("nbt", "Строка слишком длинная для NBT"));
    }
    out.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
    out.extend_from_slice(bytes);
    Ok(())
}

fn tag_id(value: &NbtValue) -> u8 {
    match value {
        NbtValue::Byte(_) => TAG_BYTE,
        NbtValue::Short(_) => TAG_SHORT,
        NbtValue::Int(_) => TAG_INT,
        NbtValue::Long(_) => TAG_LONG,
        NbtValue::Float(_) => TAG_FLOAT,
        NbtValue::Double(_) => TAG_DOUBLE,
        NbtValue::ByteArray(_) => TAG_BYTE_ARRAY,
        NbtValue::String(_) => TAG_STRING,
        NbtValue::List(_) => TAG_LIST,
        NbtValue::Compound(_) => TAG_COMPOUND,
        NbtValue::IntArray(_) => TAG_INT_ARRAY,
        NbtValue::LongArray(_) => TAG_LONG_ARRAY,
    }
}

fn write_payload(out: &mut Vec<u8>, value: &NbtValue) -> Result<()> {
    match value {
        NbtValue::Byte(value) => out.push(*value as u8),
        NbtValue::Short(value) => out.extend_from_slice(&value.to_be_bytes()),
        NbtValue::Int(value) => out.extend_from_slice(&value.to_be_bytes()),
        NbtValue::Long(value) => out.extend_from_slice(&value.to_be_bytes()),
        NbtValue::Float(value) => out.extend_from_slice(&value.to_bits().to_be_bytes()),
        NbtValue::Double(value) => out.extend_from_slice(&value.to_bits().to_be_bytes()),
        NbtValue::ByteArray(bytes) => {
            out.extend_from_slice(&(bytes.len() as i32).to_be_bytes());
            out.extend_from_slice(bytes);
        }
        NbtValue::String(value) => write_string(out, value)?,
        NbtValue::List(items) => {
            let element_type = items.first().map(tag_id).unwrap_or(TAG_END);
            out.push(element_type);
            out.extend_from_slice(&(items.len() as i32).to_be_bytes());
            for item in items {
                write_payload(out, item)?;
            }
        }
        NbtValue::Compound(map) => {
            for (key, child) in map {
                out.push(tag_id(child));
                write_string(out, key)?;
                write_payload(out, child)?;
            }
            out.push(TAG_END);
        }
        NbtValue::IntArray(items) => {
            out.extend_from_slice(&(items.len() as i32).to_be_bytes());
            for item in items {
                out.extend_from_slice(&item.to_be_bytes());
            }
        }
        NbtValue::LongArray(items) => {
            out.extend_from_slice(&(items.len() as i32).to_be_bytes());
            for item in items {
                out.extend_from_slice(&item.to_be_bytes());
            }
        }
    }
    Ok(())
}

pub fn write_nbt_file(path: &Path, root: &NbtValue) -> Result<()> {
    let mut payload = Vec::new();
    payload.push(tag_id(root));
    write_string(&mut payload, "")?;
    write_payload(&mut payload, root)?;

    let file = std::fs::File::create(path)
        .map_err(|e| AppError::io(format!("Не удалось создать {}", path.display()), e))?;
    let mut encoder = flate2::write::GzEncoder::new(file, flate2::Compression::default());
    encoder.write_all(&payload)?;
    encoder.finish()?;
    Ok(())
}

pub fn world_name(level_dat: &Path) -> Option<String> {
    let root = read_nbt_file(level_dat).ok()?;
    let data = root.get("Data")?;
    data.get_str("LevelName")
        .map(|name| name.to_string())
        .filter(|name| !name.trim().is_empty())
}

pub fn world_last_played(level_dat: &Path) -> Option<i64> {
    let root = read_nbt_file(level_dat).ok()?;
    let data = root.get("Data")?;
    data.get_i64("LastPlayed")
}
