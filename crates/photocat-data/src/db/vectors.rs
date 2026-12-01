//! How a vector lies in the database (M33.2).
//!
//! `embeddings.vec` and `faces.embedding` hold f16 little-endian since schema 13: a 512-number
//! vector takes 1 024 B instead of 2 048 B, so the 45 941-file archive stores ~47 MB of vectors
//! instead of ~94 MB. The price in precision is below every threshold the app decides with: a tag
//! is confident when it leads the second by 0.01 and the cosine of two different faces differs by
//! hundredths, while an f16 number near 0.04 keeps 3e-5 (a normalized CLIP or ArcFace component),
//! and the measured top-1/top-3 of `eval --labels` does not move.
//!
//! The conversion is written here rather than taken from a crate: `f16` is still unstable on
//! stable Rust (issue #116909) and forty lines are not a dependency (AGENTS.md §6). A row names
//! the form it was written in (`dtype`), so a database of schema 12 is still read as f32 until the
//! migration rewrites it once — a value is decoded by what its own row says, not by a constant.

use anyhow::Result;
use rusqlite::{params, Connection};

/// The `dtype` of every row this build writes.
pub const DTYPE_F16: &str = "f16";
/// The `dtype` of a schema 12 database; the migration of schema 13 rewrites those rows once.
pub const DTYPE_F32: &str = "f32";

/// A vector as the database takes it: f16 little-endian, two bytes a number.
pub fn f16_blob(v: &[f32]) -> Vec<u8> {
    let mut blob = Vec::with_capacity(v.len() * 2);
    for x in v {
        blob.extend_from_slice(&f32_to_f16(*x).to_le_bytes());
    }
    blob
}

/// The floats of a stored BLOB, in the form its row's `dtype` names. An unknown name reads as
/// f32 — the form of the printed schema 12, the only other form a database can hold.
pub fn decode(blob: &[u8], dtype: &str) -> Vec<f32> {
    if dtype == DTYPE_F16 {
        f16_from_blob(blob)
    } else {
        f32_from_blob(blob)
    }
}

/// A BLOB of f32 little-endian numbers: the input of the migration and of an old row.
pub fn f32_from_blob(blob: &[u8]) -> Vec<f32> {
    blob.as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

/// A BLOB of f16 little-endian numbers.
pub fn f16_from_blob(blob: &[u8]) -> Vec<f32> {
    blob.as_chunks::<2>()
        .0
        .iter()
        .map(|b| f16_to_f32(u16::from_le_bytes(*b)))
        .collect()
}

/// f32 → f16, round to nearest, ties to even — the rule IEEE 754 and the standard library use, so
/// a value does not depend on the machine that wrote it.
pub fn f32_to_f16(x: f32) -> u16 {
    let bits = x.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32;
    let mant = bits & 0x007f_ffff;
    // Inf and NaN: an f16 NaN keeps a payload, so it stays "not a number" after a round trip.
    if exp == 0xff {
        return sign | 0x7c00 | if mant != 0 { 0x0200 } else { 0 };
    }
    let e = exp - 127 + 15;
    if e >= 0x1f {
        return sign | 0x7c00; // above the largest f16: infinity
    }
    if e <= 0 {
        // A subnormal f16 or zero; below 2^-25 there is nothing left to say but the sign.
        if e < -10 {
            return sign;
        }
        let m = mant | 0x0080_0000;
        let shift = (14 - e) as u32;
        let half = 1u32 << (shift - 1);
        let rem = m & ((1u32 << shift) - 1);
        let mut v = (m >> shift) as u16;
        if rem > half || (rem == half && v & 1 == 1) {
            v += 1; // the carry of the last subnormal lands on the first normal — that is right
        }
        return sign | v;
    }
    let mut h = ((e as u32) << 10) | (mant >> 13);
    let rem = mant & 0x1fff;
    if rem > 0x1000 || (rem == 0x1000 && h & 1 == 1) {
        h += 1; // a carry into the exponent field is the rounding of the largest f16 into inf
    }
    sign | h as u16
}

/// f16 → f32, exact: every f16 number is an f32 number, and no value is lost on the way back.
pub fn f16_to_f32(h: u16) -> f32 {
    let sign = ((h & 0x8000) as u32) << 16;
    let exp = ((h >> 10) & 0x1f) as u32;
    let mant = (h & 0x03ff) as u32;
    let bits = if exp == 0x1f {
        sign | 0x7f80_0000 | (mant << 13) // inf and NaN
    } else if exp == 0 {
        if mant == 0 {
            sign // a zero, and its sign is kept
        } else {
            // A subnormal: shift the leading bit into place; each shift is one exponent less.
            let mut e = 113u32;
            let mut m = mant;
            while m & 0x0400 == 0 {
                m <<= 1;
                e -= 1;
            }
            sign | (e << 23) | ((m & 0x03ff) << 13)
        }
    } else {
        sign | ((exp + 112) << 23) | (mant << 13)
    };
    f32::from_bits(bits)
}

/// Rewrite the vector BLOBs of a schema 12 database as f16 (M33.2). Both tables in one
/// transaction: an upgrade either lands whole or leaves the store exactly as it was.
pub(super) fn shrink_vectors(c: &Connection) -> Result<()> {
    let tx = c.unchecked_transaction()?;
    for (table, column) in [("embeddings", "vec"), ("faces", "embedding")] {
        shrink_vector_column(&tx, table, column)?;
    }
    tx.commit()?;
    Ok(())
}

/// One table's vectors, rowid by rowid, a thousand rows at a time inside the caller's transaction.
/// The new BLOB and its `dtype` are one UPDATE, so a row never claims f16 while holding f32.
fn shrink_vector_column(c: &Connection, table: &str, column: &str) -> Result<()> {
    let select = format!(
        "SELECT rowid, {column}, dtype FROM {table}
         WHERE rowid > ?1 AND dtype <> '{DTYPE_F16}' ORDER BY rowid LIMIT 1000"
    );
    let update = format!("UPDATE {table} SET {column}=?1, dtype=?2 WHERE rowid=?3");
    let mut last = 0i64;
    loop {
        let batch: Vec<(i64, Vec<u8>)> = {
            let mut st = c.prepare(&select)?;
            let rows = st.query_map([last], |r| {
                let blob: Vec<u8> = r.get(1)?;
                let dtype: String = r.get(2)?;
                Ok((r.get(0)?, f16_blob(&decode(&blob, &dtype))))
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        let Some(&(last_id, _)) = batch.last() else {
            break;
        };
        {
            let mut st = c.prepare(&update)?;
            for (id, blob) in &batch {
                st.execute(params![blob, DTYPE_F16, id])?;
            }
        }
        last = last_id;
    }
    Ok(())
}
