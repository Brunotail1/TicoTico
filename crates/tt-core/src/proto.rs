//! Minimal protobuf wire-format reader. Enough to read the handful of
//! messages stored inside Anki packages without a code generator.

use crate::error::{Error, Result};

#[derive(Debug, Clone)]
pub enum Value<'a> {
    Varint(u64),
    Fixed64(u64),
    Bytes(&'a [u8]),
    Fixed32(u32),
}

#[derive(Debug, Clone, Default)]
pub struct Message<'a> {
    pub fields: Vec<(u32, Value<'a>)>,
}

fn read_varint(buf: &[u8], pos: &mut usize) -> Result<u64> {
    let mut out = 0u64;
    let mut shift = 0;
    loop {
        let b = *buf.get(*pos).ok_or_else(|| Error::Format("truncated varint".into()))?;
        *pos += 1;
        out |= ((b & 0x7f) as u64) << shift;
        if b & 0x80 == 0 {
            return Ok(out);
        }
        shift += 7;
        if shift > 63 {
            return Err(Error::Format("varint too long".into()));
        }
    }
}

impl<'a> Message<'a> {
    pub fn parse(buf: &'a [u8]) -> Result<Self> {
        let mut pos = 0;
        let mut fields = Vec::new();
        while pos < buf.len() {
            let key = read_varint(buf, &mut pos)?;
            let num = (key >> 3) as u32;
            let val = match key & 7 {
                0 => Value::Varint(read_varint(buf, &mut pos)?),
                1 => {
                    let b = buf.get(pos..pos + 8).ok_or_else(|| Error::Format("truncated fixed64".into()))?;
                    pos += 8;
                    Value::Fixed64(u64::from_le_bytes(b.try_into().unwrap()))
                }
                2 => {
                    let len = read_varint(buf, &mut pos)? as usize;
                    let b = buf.get(pos..pos + len).ok_or_else(|| Error::Format("truncated bytes".into()))?;
                    pos += len;
                    Value::Bytes(b)
                }
                5 => {
                    let b = buf.get(pos..pos + 4).ok_or_else(|| Error::Format("truncated fixed32".into()))?;
                    pos += 4;
                    Value::Fixed32(u32::from_le_bytes(b.try_into().unwrap()))
                }
                t => return Err(Error::Format(format!("unsupported wire type {t}"))),
            };
            fields.push((num, val));
        }
        Ok(Message { fields })
    }

    fn last(&self, num: u32) -> Option<&Value<'a>> {
        self.fields.iter().rev().find(|(n, _)| *n == num).map(|(_, v)| v)
    }

    pub fn uint(&self, num: u32) -> u64 {
        match self.last(num) {
            Some(Value::Varint(v)) => *v,
            Some(Value::Fixed64(v)) => *v,
            Some(Value::Fixed32(v)) => *v as u64,
            _ => 0,
        }
    }

    pub fn int(&self, num: u32) -> i64 {
        self.uint(num) as i64
    }

    pub fn bool(&self, num: u32) -> bool {
        self.uint(num) != 0
    }

    pub fn float(&self, num: u32) -> f32 {
        match self.last(num) {
            Some(Value::Fixed32(v)) => f32::from_bits(*v),
            _ => 0.0,
        }
    }

    pub fn bytes(&self, num: u32) -> Option<&'a [u8]> {
        match self.last(num) {
            Some(Value::Bytes(b)) => Some(b),
            _ => None,
        }
    }

    pub fn string(&self, num: u32) -> String {
        self.bytes(num)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    }

    pub fn message(&self, num: u32) -> Result<Option<Message<'a>>> {
        self.bytes(num).map(Message::parse).transpose()
    }

    pub fn messages(&self, num: u32) -> Result<Vec<Message<'a>>> {
        self.fields
            .iter()
            .filter(|(n, _)| *n == num)
            .filter_map(|(_, v)| match v {
                Value::Bytes(b) => Some(Message::parse(b)),
                _ => None,
            })
            .collect()
    }

    /// Repeated float, packed or not.
    pub fn floats(&self, num: u32) -> Vec<f32> {
        let mut out = Vec::new();
        for (n, v) in &self.fields {
            if *n != num {
                continue;
            }
            match v {
                Value::Fixed32(x) => out.push(f32::from_bits(*x)),
                Value::Bytes(b) => {
                    for c in b.chunks_exact(4) {
                        out.push(f32::from_le_bytes(c.try_into().unwrap()));
                    }
                }
                _ => {}
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_fields() {
        // field 1 varint 3, field 2 string "hi", field 3 packed floats [1.0, 2.0]
        let mut buf = vec![0x08, 0x03, 0x12, 0x02, b'h', b'i', 0x1a, 0x08];
        buf.extend_from_slice(&1.0f32.to_le_bytes());
        buf.extend_from_slice(&2.0f32.to_le_bytes());
        let m = Message::parse(&buf).unwrap();
        assert_eq!(m.uint(1), 3);
        assert_eq!(m.string(2), "hi");
        assert_eq!(m.floats(3), vec![1.0, 2.0]);
    }
}
