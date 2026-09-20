//! Captured strict raw verifier (raw-codec/v1). Always strict: identifier,
//! enum membership (present and absent-default), bounded traversal, shared
//! budget and entry admission. Do not edit; changes require a new release.
use crate::{DecodeBudget, DecodeLimits};
use serde_json::Value;

/// Internal captured limit record; converted from the stable public type.
#[derive(Debug, Clone, Copy)]
struct CapturedLimits {
    max_bytes: usize,
    max_depth: usize,
    max_tables: usize,
    max_apparent_bytes: usize,
    max_string_bytes: usize,
    max_detail_bytes: usize,
}
impl From<&DecodeLimits> for CapturedLimits {
    fn from(l: &DecodeLimits) -> Self {
        Self {
            max_bytes: l.max_bytes,
            max_depth: l.max_depth,
            max_tables: l.max_tables,
            max_apparent_bytes: l.max_apparent_bytes,
            max_string_bytes: l.max_string_bytes,
            max_detail_bytes: l.max_detail_bytes,
        }
    }
}
#[derive(Debug, Default)]
struct CapturedBudget {
    tables: usize,
    apparent_bytes: usize,
}

fn validate(limits: &CapturedLimits) -> Result<(), String> {
    if !(8..=16 * 1024 * 1024).contains(&limits.max_bytes)
        || !(1..=64).contains(&limits.max_depth)
        || !(1..=100_000).contains(&limits.max_tables)
        || !(1..=64 * 1024 * 1024).contains(&limits.max_apparent_bytes)
        || !(1..=16 * 1024 * 1024).contains(&limits.max_string_bytes)
        || !(1..=16 * 1024 * 1024).contains(&limits.max_detail_bytes)
    {
        return Err("Invalid decode limits".into());
    }
    Ok(())
}

struct Reader<'a> {
    bytes: &'a [u8],
    metadata: &'a Value,
    limits: &'a CapturedLimits,
    budget: &'a mut CapturedBudget,
}
impl Reader<'_> {
    fn bytes(&self, p: usize, n: usize) -> Result<&[u8], String> {
        self.bytes
            .get(p..p.checked_add(n).ok_or("Buffer bounds violation")?)
            .ok_or("Buffer bounds violation".into())
    }
    #[allow(clippy::manual_is_multiple_of)]
    fn aligned(&self, p: usize, n: usize) -> Result<(), String> {
        if p % n == 0 {
            Ok(())
        } else {
            Err("Misaligned field".into())
        }
    }
    fn u16(&self, p: usize) -> Result<u16, String> {
        self.aligned(p, 2)?;
        Ok(u16::from_le_bytes(self.bytes(p, 2)?.try_into().unwrap()))
    }
    fn u32(&self, p: usize) -> Result<u32, String> {
        self.aligned(p, 4)?;
        Ok(u32::from_le_bytes(self.bytes(p, 4)?.try_into().unwrap()))
    }
    fn offset(&self, p: usize) -> Result<usize, String> {
        let n = self.u32(p)? as usize;
        if n < 4 {
            return Err("Invalid offset".into());
        }
        p.checked_add(n).ok_or("Buffer bounds violation".into())
    }
    fn charge(&mut self, n: usize) -> Result<(), String> {
        self.budget.apparent_bytes = self
            .budget
            .apparent_bytes
            .checked_add(n)
            .ok_or("Apparent size limit exceeded")?;
        if self.budget.apparent_bytes > self.limits.max_apparent_bytes {
            Err("Apparent size limit exceeded".into())
        } else {
            Ok(())
        }
    }
    fn width(base: &str) -> Result<usize, String> {
        match base {
            "Bool" | "Byte" | "UByte" => Ok(1),
            "Short" | "UShort" => Ok(2),
            "Int" | "UInt" | "Float" | "String" | "Obj" | "Vector" => Ok(4),
            "Long" | "ULong" | "Double" => Ok(8),
            _ => Err("Unsupported descriptor type".into()),
        }
    }
    fn scalar(&self, base: &str, p: usize) -> Result<(), String> {
        let width = Self::width(base)?;
        self.aligned(p, width)?;
        let bytes = self.bytes(p, width)?;
        match base {
            "Bool" if bytes[0] > 1 => Err("Invalid bool".into()),
            "Float" if !f32::from_le_bytes(bytes.try_into().unwrap()).is_finite() => {
                Err("Expected finite physical quantity".into())
            }
            "Double" if !f64::from_le_bytes(bytes.try_into().unwrap()).is_finite() => {
                Err("Expected finite physical quantity".into())
            }
            _ => Ok(()),
        }
    }
    fn string(&mut self, p: usize, field: &str) -> Result<(), String> {
        let start = self.offset(p)?;
        let n = self.u32(start)? as usize;
        let limit = if matches!(field, "message" | "detail") {
            self.limits.max_detail_bytes
        } else {
            self.limits.max_string_bytes
        };
        if n > limit {
            return Err("String byte limit exceeded".into());
        }
        let end = start.checked_add(4).ok_or("Buffer bounds violation")?;
        self.charge(n.checked_add(5).ok_or("Apparent size limit exceeded")?)?;
        let bytes = self.bytes(end, n.checked_add(1).ok_or("Buffer bounds violation")?)?;
        if bytes[n] != 0 {
            return Err("Missing string terminator".into());
        }
        std::str::from_utf8(&bytes[..n]).map_err(|_| "Invalid UTF-8")?;
        Ok(())
    }
    #[allow(clippy::manual_is_multiple_of)]
    fn table(&mut self, name: &str, p: usize, depth: usize) -> Result<(), String> {
        if depth >= self.limits.max_depth {
            return Err("Maximum nesting depth exceeded".into());
        }
        self.budget.tables = self
            .budget
            .tables
            .checked_add(1)
            .ok_or("Table limit exceeded")?;
        if self.budget.tables > self.limits.max_tables {
            return Err("Table limit exceeded".into());
        }
        let signed = self.u32(p)? as i32;
        let vt = usize::try_from(p as i64 - signed as i64).map_err(|_| "Invalid vtable")?;
        let size = self.u16(vt)? as usize;
        let object_size = self.u16(vt.checked_add(2).ok_or("Buffer bounds violation")?)? as usize;
        if size < 4 || size % 2 != 0 || object_size < 4 {
            return Err("Invalid vtable".into());
        }
        self.bytes(vt, size)?;
        self.bytes(p, object_size)?;
        self.charge(size + object_size)?;
        let fields = self.metadata["objects"][name]["fields"]
            .as_array()
            .ok_or("Unknown root")?;
        for field in fields {
            if field["deprecated"] == true {
                continue;
            }
            let id = usize::try_from(field["id"].as_u64().ok_or("Invalid field ID")?)
                .map_err(|_| "Invalid field ID")?;
            let slot = id
                .checked_mul(2)
                .and_then(|n| n.checked_add(4))
                .ok_or("Invalid field ID")?;
            let offset = if slot < size {
                self.u16(vt + slot)? as usize
            } else {
                0
            };
            if offset == 0 {
                if field["required"] == true {
                    return Err("Required field absent".into());
                }
                self.enum_default(field)?;
                continue;
            }
            let t = &field["type"];
            let base = t["base_type"].as_str().ok_or("Invalid descriptor type")?;
            if offset < 4 || offset + Self::width(base)? > object_size {
                return Err("Field outside table".into());
            }
            let at = p + offset;
            let field_name = field["name"].as_str().ok_or("Invalid field name")?;
            match base {
                "Obj" => self.table(
                    t["object"].as_str().ok_or("Missing object type")?,
                    self.offset(at)?,
                    depth + 1,
                )?,
                "String" => self.string(at, field_name)?,
                "Vector" => {
                    let start = self.offset(at)?;
                    let n = self.u32(start)? as usize;
                    if n > 1_000_000 {
                        return Err("Vector limit exceeded".into());
                    }
                    let element = t["element"].as_str().ok_or("Missing vector type")?;
                    let width = Self::width(element)?;
                    let data = start.checked_add(4).ok_or("Buffer bounds violation")?;
                    let size = n.checked_mul(width).ok_or("Buffer bounds violation")?;
                    self.aligned(data, width)?;
                    self.bytes(data, size)?;
                    self.charge(4 + size)?;
                    for i in 0..n {
                        let at = data + i * width;
                        match element {
                            "Obj" => self.table(
                                t["object"].as_str().ok_or("Missing object type")?,
                                self.offset(at)?,
                                depth + 1,
                            )?,
                            "String" => self.string(at, field_name)?,
                            _ => {
                                self.scalar(element, at)?;
                                self.enum_member(t, element, at)?;
                            }
                        }
                    }
                }
                _ => {
                    self.scalar(base, at)?;
                    self.enum_member(t, base, at)?;
                }
            }
        }
        Ok(())
    }
    /// Reflected enum membership, when the field type indexes an enum descriptor.
    /// Obj/Vector indexes reference the object table instead and never match here.
    fn enum_member(&self, t: &Value, base: &str, p: usize) -> Result<(), String> {
        if !matches!(
            base,
            "Byte" | "UByte" | "Short" | "UShort" | "Int" | "UInt" | "Long" | "ULong"
        ) {
            return Ok(());
        }
        let index = t["index"].as_i64().unwrap_or(-1);
        if index < 0 {
            return Ok(());
        }
        let values = &self.metadata["enums"][index.to_string()]["values"];
        let values = match values.as_object() {
            Some(values) => values,
            None => return Ok(()),
        };
        let raw = self.bytes(p, Self::width(base)?)?;
        let value = match base {
            "Byte" => raw[0] as i8 as i128,
            "UByte" => raw[0] as i128,
            "Short" => i16::from_le_bytes(raw.try_into().unwrap()) as i128,
            "UShort" => u16::from_le_bytes(raw.try_into().unwrap()) as i128,
            "Int" => i32::from_le_bytes(raw.try_into().unwrap()) as i128,
            "UInt" => u32::from_le_bytes(raw.try_into().unwrap()) as i128,
            "Long" => i64::from_le_bytes(raw.try_into().unwrap()) as i128,
            _ => u64::from_le_bytes(raw.try_into().unwrap()) as i128,
        };
        if values.values().any(|v| {
            v.as_i64().map(|n| n as i128) == Some(value)
                || v.as_u64().map(|n| n as i128) == Some(value)
        }) {
            Ok(())
        } else {
            Err("Unknown enum value".into())
        }
    }
    /// Absent enum scalar: the reflected default must still be a member.
    fn enum_default(&self, field: &Value) -> Result<(), String> {
        let t = &field["type"];
        let base = t["base_type"].as_str().unwrap_or("");
        if !matches!(
            base,
            "Byte" | "UByte" | "Short" | "UShort" | "Int" | "UInt" | "Long" | "ULong"
        ) {
            return Ok(());
        }
        let index = t["index"].as_i64().unwrap_or(-1);
        if index < 0 {
            return Ok(());
        }
        let values = match self.metadata["enums"][index.to_string()]["values"].as_object() {
            Some(values) => values,
            None => return Ok(()),
        };
        let value = field["default_integer"].as_i64().unwrap_or(0) as i128;
        if values.values().any(|v| v.as_i64().map(|n| n as i128) == Some(value)) {
            Ok(())
        } else {
            Err("Unknown enum value".into())
        }
    }
}
/// Checked presence probe used by presence-preserving typed readers; performs its
/// own vtable/field bounds so it is safe on untrusted bytes before verification.
#[allow(clippy::manual_is_multiple_of)]
pub fn table_field_present(
    bytes: &[u8],
    table_offset: usize,
    field_id: u16,
) -> Result<bool, String> {
    let table = bytes
        .get(table_offset..table_offset.checked_add(4).ok_or("Buffer bounds violation")?)
        .ok_or("Buffer bounds violation")?;
    if table_offset % 4 != 0 {
        return Err("Misaligned field".into());
    }
    let signed = i32::from_le_bytes(table.try_into().unwrap());
    let vtable =
        usize::try_from(table_offset as i64 - signed as i64).map_err(|_| "Invalid vtable")?;
    if vtable % 2 != 0 || vtable.checked_add(4).ok_or("Buffer bounds violation")? > bytes.len() {
        return Err("Invalid vtable".into());
    }
    let size = u16::from_le_bytes(bytes[vtable..vtable + 2].try_into().unwrap()) as usize;
    let object_size =
        u16::from_le_bytes(bytes[vtable + 2..vtable + 4].try_into().unwrap()) as usize;
    if size < 4 || size % 2 != 0 || object_size < 4 {
        return Err("Invalid vtable".into());
    }
    bytes
        .get(vtable..vtable.checked_add(size).ok_or("Buffer bounds violation")?)
        .ok_or("Buffer bounds violation")?;
    bytes
        .get(
            table_offset..table_offset
                .checked_add(object_size)
                .ok_or("Buffer bounds violation")?,
        )
        .ok_or("Buffer bounds violation")?;
    let slot = 4 + field_id as usize * 2;
    if slot >= size {
        return Ok(false);
    }
    let at = vtable + slot;
    Ok(u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap()) != 0)
}

fn verify_impl(
    metadata: &Value,
    root: &str,
    bytes: &[u8],
    limits: &CapturedLimits,
    budget: &mut CapturedBudget,
    depth: usize,
) -> Result<(), String> {
    validate(limits)?;
    if depth >= limits.max_depth {
        return Err("Maximum nesting depth exceeded".into());
    }
    if budget.tables > limits.max_tables || budget.apparent_bytes > limits.max_apparent_bytes {
        return Err("Decode budget already exhausted".into());
    }
    if bytes.len() < 4 || bytes.len() > limits.max_bytes || bytes.len() > 16 * 1024 * 1024 {
        return Err("Invalid buffer size".into());
    }
    if metadata["objects"][root].as_object().is_none() {
        return Err("Unknown root".into());
    }
    if let Some(identifier) = metadata["identifiers"][root].as_str() {
        if bytes.len() < 8 || &bytes[4..8] != identifier.as_bytes() {
            return Err("Invalid root identifier".into());
        }
    }
    let mut reader = Reader {
        bytes,
        metadata,
        limits,
        budget,
    };
    let root_position = reader.offset(0)?;
    reader.table(root, root_position, depth)
}

/// Captured strict verification entrypoint: the stable public limit/budget
/// arguments are converted into the frozen internal forms here, and the shared
/// caller budget is charged back out on return.
pub fn verify_root_with_budget(
    metadata: &Value,
    root: &str,
    bytes: &[u8],
    limits: &DecodeLimits,
    budget: &mut DecodeBudget,
    initial_depth: usize,
) -> Result<(), String> {
    let captured = CapturedLimits::from(limits);
    let mut captured_budget = CapturedBudget {
        tables: budget.tables,
        apparent_bytes: budget.apparent_bytes,
    };
    let result = verify_impl(metadata, root, bytes, &captured, &mut captured_budget, initial_depth);
    budget.tables = captured_budget.tables;
    budget.apparent_bytes = captured_budget.apparent_bytes;
    result
}

pub fn verify_root(metadata: &Value, root: &str, bytes: &[u8]) -> Result<(), String> {
    verify_root_with_budget(
        metadata,
        root,
        bytes,
        &DecodeLimits::default(),
        &mut DecodeBudget::default(),
        0,
    )
}
