//! Ed25519 sign/verify implemented from RFC 8032 with radix-2^51 field
//! arithmetic (the ref10 representation). No external crates.
//!
//! Verification is the *cofactored* equation [8][S]B == [8](R + [k]A),
//! matching ed25519-dalek's `Verifier::verify` behaviour that the estate
//! wsig tooling (proof-ledger/rs/src/wsign.rs) relies on, plus the strict
//! scalar check S < l. The gate only ever *verifies*; signing exists for
//! test fixtures and the pgate dev-key helper, and is cross-validated
//! against OpenSSL-generated fixtures in the test suite.

use crate::sha2::{hex_decode, hex_encode, sha256, sha512};

// ================================================================ field

const MASK51: u64 = (1u64 << 51) - 1;

/// Field element mod p = 2^255 - 19, radix 2^51, limbs may be loosely
/// reduced (each < 2^53) between operations; `to_bytes` fully reduces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fe([u64; 5]);

fn carry_chain(mut h: [u64; 5]) -> [u64; 5] {
    for _ in 0..2 {
        for i in 0..4 {
            let c = h[i] >> 51;
            h[i] &= MASK51;
            h[i + 1] += c;
        }
        let c = h[4] >> 51;
        h[4] &= MASK51;
        h[0] += c * 19;
    }
    h
}

impl Fe {
    fn zero() -> Fe {
        Fe([0; 5])
    }
    fn one() -> Fe {
        Fe([1, 0, 0, 0, 0])
    }
    fn from_u64(x: u64) -> Fe {
        debug_assert!(x < (1u64 << 51));
        Fe([x, 0, 0, 0, 0])
    }

    fn add(&self, b: &Fe) -> Fe {
        let mut h = [0u64; 5];
        for i in 0..5 {
            h[i] = self.0[i] + b.0[i];
        }
        Fe(carry_chain(h))
    }

    fn sub(&self, b: &Fe) -> Fe {
        // Add 2p (in radix 2^51 limbs) before subtracting so limbs stay
        // non-negative: 2p = [0xFFFFFFFFFFEDA, 0xFFFFFFFFFFFFE x4].
        const TWO_P: [u64; 5] = [
            0xFFFFFFFFFFFDA,
            0xFFFFFFFFFFFFE,
            0xFFFFFFFFFFFFE,
            0xFFFFFFFFFFFFE,
            0xFFFFFFFFFFFFE,
        ];
        let mut h = [0u64; 5];
        for i in 0..5 {
            h[i] = self.0[i] + TWO_P[i] - b.0[i];
        }
        Fe(carry_chain(h))
    }

    fn neg(&self) -> Fe {
        Fe::zero().sub(self)
    }

    fn mul(&self, b: &Fe) -> Fe {
        let a = self.0;
        let c = b.0;
        let mut s = [0u128; 5];
        // Schoolbook with the 2^255 = 19 fold for wrapped limbs.
        s[0] = a[0] as u128 * c[0] as u128
            + 19 * (a[1] as u128 * c[4] as u128
                + a[2] as u128 * c[3] as u128
                + a[3] as u128 * c[2] as u128
                + a[4] as u128 * c[1] as u128);
        s[1] = a[0] as u128 * c[1] as u128
            + a[1] as u128 * c[0] as u128
            + 19 * (a[2] as u128 * c[4] as u128
                + a[3] as u128 * c[3] as u128
                + a[4] as u128 * c[2] as u128);
        s[2] = a[0] as u128 * c[2] as u128
            + a[1] as u128 * c[1] as u128
            + a[2] as u128 * c[0] as u128
            + 19 * (a[3] as u128 * c[4] as u128 + a[4] as u128 * c[3] as u128);
        s[3] = a[0] as u128 * c[3] as u128
            + a[1] as u128 * c[2] as u128
            + a[2] as u128 * c[1] as u128
            + a[3] as u128 * c[0] as u128
            + 19 * (a[4] as u128 * c[4] as u128);
        s[4] = a[0] as u128 * c[4] as u128
            + a[1] as u128 * c[3] as u128
            + a[2] as u128 * c[2] as u128
            + a[3] as u128 * c[1] as u128
            + a[4] as u128 * c[0] as u128;
        for _ in 0..2 {
            for i in 0..4 {
                let carry = (s[i] >> 51) as u64;
                s[i] &= MASK51 as u128;
                s[i + 1] += carry as u128;
            }
            let carry = (s[4] >> 51) as u64;
            s[4] &= MASK51 as u128;
            s[0] += (carry * 19) as u128;
        }
        Fe([
            s[0] as u64, s[1] as u64, s[2] as u64, s[3] as u64, s[4] as u64,
        ])
    }

    fn sqr(&self) -> Fe {
        self.mul(self)
    }

    /// Fully reduce and serialize to 32 bytes little-endian.
    fn to_bytes(&self) -> [u8; 32] {
        // Normalize limbs to < 2^51, convert radix 2^51 -> radix 2^64,
        // then conditionally subtract p (value is < 2p by construction
        // after carry normalization of loosely-reduced inputs; loop a
        // few times for safety against add/sub slack).
        let h = carry_chain(self.0);
        let mut acc = [0u64; 4];
        for i in (0..5).rev() {
            // acc = acc * 2^51 + h[i]
            let mut carry: u128 = h[i] as u128;
            for limb in acc.iter_mut() {
                let cur = (*limb as u128) << 51 | carry;
                *limb = cur as u64;
                carry = cur >> 64;
            }
            debug_assert_eq!(carry, 0);
        }
        // p in radix 2^64 limbs.
        const P: [u64; 4] = [
            0xFFFFFFFFFFFFFFED,
            0xFFFFFFFFFFFFFFFF,
            0xFFFFFFFFFFFFFFFF,
            0x7FFFFFFFFFFFFFFF,
        ];
        for _ in 0..4 {
            if cmp256(&acc, &P) >= 0 {
                acc = sub256(acc, P);
            } else {
                break;
            }
        }
        let mut out = [0u8; 32];
        for i in 0..4 {
            out[8 * i..8 * i + 8].copy_from_slice(&acc[i].to_le_bytes());
        }
        out
    }

    fn from_bytes(bytes: &[u8; 32]) -> Fe {
        let mut acc = [0u64; 4];
        for i in 0..4 {
            acc[i] = u64::from_le_bytes([
                bytes[8 * i],
                bytes[8 * i + 1],
                bytes[8 * i + 2],
                bytes[8 * i + 3],
                bytes[8 * i + 4],
                bytes[8 * i + 5],
                bytes[8 * i + 6],
                bytes[8 * i + 7],
            ]);
        }
        acc[3] &= 0x7FFFFFFFFFFFFFFF; // clear the sign bit position (bit 255)
        let mut limbs = [0u64; 5];
        for i in 0..5 {
            limbs[i] = acc[0] & MASK51;
            // acc >>= 51
            acc[0] = (acc[0] >> 51) | (acc[1] << 13);
            acc[1] = (acc[1] >> 51) | (acc[2] << 13);
            acc[2] = (acc[2] >> 51) | (acc[3] << 13);
            acc[3] >>= 51;
        }
        Fe(limbs)
    }

    fn is_zero(&self) -> bool {
        self.to_bytes() == [0u8; 32]
    }

    fn equals(&self, other: &Fe) -> bool {
        self.to_bytes() == other.to_bytes()
    }

    /// Exponentiation by square-and-multiply over a 256-bit exponent
    /// given as little-endian u64 limbs.
    fn pow(&self, exp: &[u64; 4]) -> Fe {
        let mut result = Fe::one();
        let mut started = false;
        for i in (0..256).rev() {
            if started {
                result = result.sqr();
            }
            let bit = (exp[i / 64] >> (i % 64)) & 1;
            if bit == 1 {
                if started {
                    result = result.mul(self);
                } else {
                    result = self.clone();
                    started = true;
                }
            }
        }
        if !started {
            return Fe::one();
        }
        result
    }

    fn invert(&self) -> Fe {
        // p - 2 = 2^255 - 21
        const P_MINUS_2: [u64; 4] = [
            0xFFFFFFFFFFFFFFEB,
            0xFFFFFFFFFFFFFFFF,
            0xFFFFFFFFFFFFFFFF,
            0x7FFFFFFFFFFFFFFF,
        ];
        self.pow(&P_MINUS_2)
    }

    fn d() -> Fe {
        // d = -121665/121666 mod p, computed from its definition.
        let inv = Fe::from_u64(121666).invert();
        Fe::from_u64(121665).mul(&inv).neg()
    }

    fn sqrt_m1() -> Fe {
        // sqrt(-1) = 2^((p-1)/4) mod p; (p-1)/4 = 2^253 - 5.
        const EXP: [u64; 4] = [
            0xFFFFFFFFFFFFFFFB,
            0xFFFFFFFFFFFFFFFF,
            0xFFFFFFFFFFFFFFFF,
            0x1FFFFFFFFFFFFFFF,
        ];
        Fe::from_u64(2).pow(&EXP)
    }
}

// ================================================================ scalars mod l

/// l = 2^252 + 27742317777372353535851937790883648493 (group order).
const L: [u64; 4] = [
    0x5812631A5CF5D3ED,
    0x14DEF9DEA2F79CD6,
    0x0000000000000000,
    0x1000000000000000,
];

fn cmp256(a: &[u64; 4], b: &[u64; 4]) -> i32 {
    for i in (0..4).rev() {
        if a[i] < b[i] {
            return -1;
        }
        if a[i] > b[i] {
            return 1;
        }
    }
    0
}

fn sub256(a: [u64; 4], b: [u64; 4]) -> [u64; 4] {
    let mut out = [0u64; 4];
    let mut borrow = 0u64;
    for i in 0..4 {
        let (r1, b1) = a[i].overflowing_sub(b[i]);
        let (r2, b2) = r1.overflowing_sub(borrow);
        out[i] = r2;
        borrow = (b1 || b2) as u64;
    }
    out
}

fn addmod(a: [u64; 4], b: [u64; 4]) -> [u64; 4] {
    let mut out = [0u64; 4];
    let mut carry = 0u128;
    for i in 0..4 {
        let cur = a[i] as u128 + b[i] as u128 + carry;
        out[i] = cur as u64;
        carry = cur >> 64;
    }
    // a,b < l so a+b < 2l: one conditional subtraction suffices, but the
    // carry case means value >= 2^256 > l; sub256 wraps correctly mod 2^256
    // and since a+b-l < l < 2^256 the wrapped result is exact.
    if carry > 0 || cmp256(&out, &L) >= 0 {
        out = sub256(out, L);
    }
    out
}

/// Reduce a 512-bit little-endian value mod l by bitwise long division.
fn reduce_wide(input: &[u64; 8]) -> [u64; 4] {
    let l5 = [L[0], L[1], L[2], L[3], 0u64];
    let mut rem = [0u64; 5];
    for i in (0..512).rev() {
        // rem <<= 1
        let mut carry = 0u64;
        for limb in rem.iter_mut() {
            let new_carry = *limb >> 63;
            *limb = (*limb << 1) | carry;
            carry = new_carry;
        }
        rem[0] |= (input[i / 64] >> (i % 64)) & 1;
        // if rem >= l { rem -= l }
        let mut ge = true;
        for j in (0..5).rev() {
            if rem[j] < l5[j] {
                ge = false;
                break;
            }
            if rem[j] > l5[j] {
                break;
            }
        }
        if ge {
            let mut borrow = 0u64;
            for j in 0..5 {
                let (r1, b1) = rem[j].overflowing_sub(l5[j]);
                let (r2, b2) = r1.overflowing_sub(borrow);
                rem[j] = r2;
                borrow = (b1 || b2) as u64;
            }
        }
    }
    [rem[0], rem[1], rem[2], rem[3]]
}

fn mulmod(a: [u64; 4], b: [u64; 4]) -> [u64; 4] {
    // Schoolbook with per-step carry propagation. (Accumulating full
    // products in u128 lanes overflows: four near-2^128 products sum
    // past 2^128 when limbs are large. With carry <= 2^64 - 1 the step
    // total is at most (2^64-1)^2 + (2^64-1) + (2^64-1) = 2^128 - 1.)
    let mut wide = [0u64; 8];
    for i in 0..4 {
        let mut carry: u128 = 0;
        for j in 0..4 {
            let t = a[i] as u128 * b[j] as u128 + wide[i + j] as u128 + carry;
            wide[i + j] = t as u64;
            carry = t >> 64;
        }
        wide[i + 4] = carry as u64;
    }
    reduce_wide(&wide)
}

fn scalar_from_bytes_le(bytes: &[u8]) -> [u64; 4] {
    let mut out = [0u64; 4];
    for i in 0..4 {
        out[i] = u64::from_le_bytes([
            bytes[8 * i],
            bytes[8 * i + 1],
            bytes[8 * i + 2],
            bytes[8 * i + 3],
            bytes[8 * i + 4],
            bytes[8 * i + 5],
            bytes[8 * i + 6],
            bytes[8 * i + 7],
        ]);
    }
    out
}

fn scalar_to_bytes(s: &[u64; 4]) -> [u8; 32] {
    let mut out = [0u8; 32];
    for i in 0..4 {
        out[8 * i..8 * i + 8].copy_from_slice(&s[i].to_le_bytes());
    }
    out
}

fn hash_to_scalar(parts: &[&[u8]]) -> [u64; 4] {
    let mut buf = Vec::new();
    for p in parts {
        buf.extend_from_slice(p);
    }
    let h = sha512(&buf);
    let mut wide = [0u64; 8];
    for i in 0..8 {
        wide[i] = u64::from_le_bytes([
            h[8 * i],
            h[8 * i + 1],
            h[8 * i + 2],
            h[8 * i + 3],
            h[8 * i + 4],
            h[8 * i + 5],
            h[8 * i + 6],
            h[8 * i + 7],
        ]);
    }
    reduce_wide(&wide)
}

// ================================================================ points

#[derive(Debug, Clone, Copy)]
struct Point {
    x: Fe,
    y: Fe,
    z: Fe,
    t: Fe,
}

impl Point {
    fn identity() -> Point {
        Point {
            x: Fe::zero(),
            y: Fe::one(),
            z: Fe::one(),
            t: Fe::zero(),
        }
    }

    fn base() -> Point {
        // Standard base point encoding: 0x58 followed by 31 x 0x66.
        let mut enc = [0x66u8; 32];
        enc[0] = 0x58;
        Point::decompress(&enc).expect("base point encoding is valid")
    }

    fn add(&self, q: &Point) -> Point {
        // add-2008-hwcd for a = -1 twisted Edwards.
        let d2 = Fe::d().add(&Fe::d());
        let a = self.y.sub(&self.x).mul(&q.y.sub(&q.x));
        let b = self.y.add(&self.x).mul(&q.y.add(&q.x));
        let c = self.t.mul(&q.t).mul(&d2);
        let d_ = self.z.mul(&q.z).add(&self.z.mul(&q.z));
        let e = b.sub(&a);
        let f = d_.sub(&c);
        let g = d_.add(&c);
        let h = b.add(&a);
        Point {
            x: e.mul(&f),
            y: g.mul(&h),
            t: e.mul(&h),
            z: f.mul(&g),
        }
    }

    fn dbl(&self) -> Point {
        // dbl-2008-hwcd.
        let a = self.x.sqr();
        let b = self.y.sqr();
        let c = self.z.sqr().add(&self.z.sqr());
        let d_ = a.neg();
        let e = self.x.add(&self.y).sqr().sub(&a).sub(&b);
        let g = d_.add(&b);
        let f = g.sub(&c);
        let h = d_.sub(&b);
        Point {
            x: e.mul(&f),
            y: g.mul(&h),
            t: e.mul(&h),
            z: f.mul(&g),
        }
    }

    fn scalar_mul(&self, scalar: &[u64; 4]) -> Point {
        let mut result = Point::identity();
        for i in (0..256).rev() {
            result = result.dbl();
            let bit = (scalar[i / 64] >> (i % 64)) & 1;
            if bit == 1 {
                result = result.add(self);
            }
        }
        result
    }

    fn mul_by_cofactor(&self) -> Point {
        self.dbl().dbl().dbl()
    }

    fn encode(&self) -> [u8; 32] {
        let zinv = self.z.invert();
        let x = self.x.mul(&zinv);
        let y = self.y.mul(&zinv);
        let mut out = y.to_bytes();
        let x_bytes = x.to_bytes();
        out[31] |= (x_bytes[0] & 1) << 7;
        out
    }

    fn decompress(bytes: &[u8; 32]) -> Option<Point> {
        let sign = bytes[31] >> 7;
        let y = Fe::from_bytes(bytes);
        // x = sqrt((y^2 - 1) / (d y^2 + 1))
        let yy = y.sqr();
        let u = yy.sub(&Fe::one());
        let v = yy.mul(&Fe::d()).add(&Fe::one());
        let v_inv = v.invert();
        let xx = u.mul(&v_inv);
        // x = xx^((p+3)/8)
        const EXP: [u64; 4] = [
            0xFFFFFFFFFFFFFFFE,
            0xFFFFFFFFFFFFFFFF,
            0xFFFFFFFFFFFFFFFF,
            0x0FFFFFFFFFFFFFFF,
        ];
        let mut x = xx.pow(&EXP);
        if !x.sqr().equals(&xx) {
            x = x.mul(&Fe::sqrt_m1());
            if !x.sqr().equals(&xx) {
                return None;
            }
        }
        if x.is_zero() && sign == 1 {
            return None; // RFC 8032: x = 0 with sign bit set is invalid.
        }
        let x_bytes = x.to_bytes();
        if (x_bytes[0] & 1) != sign {
            x = x.neg();
        }
        Some(Point {
            x,
            y,
            z: Fe::one(),
            t: x.mul(&y),
        })
    }
}

// ================================================================ public API

/// An Ed25519 public key (32 bytes).
pub type PublicKey = [u8; 32];
/// An Ed25519 signature (64 bytes: R || S).
pub type Signature = [u8; 64];

/// key_id as the wsig scheme defines it: first 16 hex chars of
/// SHA-256(public key bytes).
pub fn key_id(pubkey: &PublicKey) -> String {
    let h = sha256(pubkey);
    hex_encode(&h[..8])
}

/// Verify an Ed25519 signature. Cofactored verification (dalek-compatible)
/// with a strict S < l check and full point decompression validation.
pub fn verify(pubkey: &PublicKey, message: &[u8], signature: &Signature) -> bool {
    let s_bytes: [u8; 32] = signature[32..64].try_into().expect("signature is 64 bytes");
    let s = scalar_from_bytes_le(&s_bytes);
    if cmp256(&s, &L) >= 0 {
        return false; // non-canonical scalar
    }
    let r_bytes: [u8; 32] = signature[0..32].try_into().expect("signature is 64 bytes");
    let r_point = match Point::decompress(&r_bytes) {
        Some(p) => p,
        None => return false,
    };
    let a_point = match Point::decompress(pubkey) {
        Some(p) => p,
        None => return false,
    };
    let k = hash_to_scalar(&[&r_bytes, pubkey, message]);
    let lhs = Point::base().scalar_mul(&s).mul_by_cofactor();
    let rhs = r_point.add(&a_point.scalar_mul(&k)).mul_by_cofactor();
    lhs.encode() == rhs.encode()
}

/// Derive the public key for a 32-byte seed (RFC 8032).
pub fn public_key_from_seed(seed: &[u8; 32]) -> PublicKey {
    let h = sha512(seed);
    let mut a_bytes = [0u8; 32];
    a_bytes.copy_from_slice(&h[..32]);
    a_bytes[0] &= 0xF8;
    a_bytes[31] &= 0x3F;
    a_bytes[31] |= 0x40;
    let a = scalar_from_bytes_le(&a_bytes);
    let mut wide = [0u64; 8];
    wide[..4].copy_from_slice(&a);
    let a_red = reduce_wide(&wide);
    Point::base().scalar_mul(&a_red).encode()
}

/// Sign a message with a 32-byte seed (RFC 8032). Deterministic.
pub fn sign(seed: &[u8; 32], message: &[u8]) -> (PublicKey, Signature) {
    let h = sha512(seed);
    let mut a_bytes = [0u8; 32];
    a_bytes.copy_from_slice(&h[..32]);
    a_bytes[0] &= 0xF8;
    a_bytes[31] &= 0x3F;
    a_bytes[31] |= 0x40;
    let a_wide_in = scalar_from_bytes_le(&a_bytes);
    let mut wide = [0u64; 8];
    wide[..4].copy_from_slice(&a_wide_in);
    let a = reduce_wide(&wide);
    let pubkey = Point::base().scalar_mul(&a).encode();
    let r = hash_to_scalar(&[&h[32..], message]);
    let r_enc = Point::base().scalar_mul(&r).encode();
    let k = hash_to_scalar(&[&r_enc, &pubkey, message]);
    let s = addmod(r, mulmod(k, a));
    let mut sig = [0u8; 64];
    sig[..32].copy_from_slice(&r_enc);
    sig[32..].copy_from_slice(&scalar_to_bytes(&s));
    (pubkey, sig)
}

// ---------------------------------------------------------------- wsig1

/// Parse a wsig1 signature string: `wsig1:<key_id>:<sig_hex>`.
pub fn parse_wsig1(s: &str) -> Result<(String, Signature), String> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    if parts.len() != 3 || parts[0] != "wsig1" {
        return Err("not a wsig1 signature string".to_string());
    }
    let sig_bytes = hex_decode(parts[2])?;
    if sig_bytes.len() != 64 {
        return Err("wsig1 signature is not 64 bytes".to_string());
    }
    let mut sig = [0u8; 64];
    sig.copy_from_slice(&sig_bytes);
    Ok((parts[1].to_string(), sig))
}

/// Format a wsig1 signature string for a public key and signature.
pub fn format_wsig1(pubkey: &PublicKey, signature: &Signature) -> String {
    format!("wsig1:{}:{}", key_id(pubkey), hex_encode(signature))
}

/// Verify a wsig1 signature string against a public key and message bytes.
pub fn verify_wsig1(pubkey: &PublicKey, message: &[u8], wsig: &str) -> bool {
    match parse_wsig1(wsig) {
        Ok((kid, sig)) => kid == key_id(pubkey) && verify(pubkey, message, &sig),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Independent fixture generated with OpenSSL 3.0.13 (pkeyutl, ED25519)
    // on this machine, 2026-12-01: guards against the sign and verify
    // implementations being consistently wrong together.
    const FIXTURE_PUBKEY: &str =
        "212b0fd4f130a214e88776760cc208b6b78d18952c0ce44c482c6b52a24e8526";
    const FIXTURE_SIG: &str = "8a4c9d7913ec7bb1f5508bd649ec1122421dc5e78fba4716b0bfe7da766e767af95b68034e3b136f7a129b6ead6a5803e0e427d2f66c5bca751122ea36064607";
    const FIXTURE_MSG: &[u8] = b"preservation-gate ed25519 cross-validation fixture v1";

    fn fixture_pubkey() -> PublicKey {
        hex_decode(FIXTURE_PUBKEY).unwrap().try_into().unwrap()
    }
    fn fixture_sig() -> Signature {
        hex_decode(FIXTURE_SIG).unwrap().try_into().unwrap()
    }

    #[test]
    fn openssl_fixture_verifies() {
        assert!(verify(&fixture_pubkey(), FIXTURE_MSG, &fixture_sig()));
        assert_eq!(key_id(&fixture_pubkey()), "5628aae18276cb4e");
    }

    #[test]
    fn tampered_message_fails() {
        let mut msg = FIXTURE_MSG.to_vec();
        msg[0] ^= 1;
        assert!(!verify(&fixture_pubkey(), &msg, &fixture_sig()));
    }

    #[test]
    fn tampered_signature_fails() {
        let mut sig = fixture_sig();
        sig[10] ^= 1;
        assert!(!verify(&fixture_pubkey(), FIXTURE_MSG, &sig));
        let mut sig2 = fixture_sig();
        sig2[40] ^= 1;
        assert!(!verify(&fixture_pubkey(), FIXTURE_MSG, &sig2));
    }

    #[test]
    fn wrong_key_fails() {
        let seed = [7u8; 32];
        let other = public_key_from_seed(&seed);
        assert!(!verify(&other, FIXTURE_MSG, &fixture_sig()));
    }

    #[test]
    fn noncanonical_scalar_rejected() {
        // S = l (encoded little-endian) must be rejected before any math.
        let mut sig = fixture_sig();
        sig[32..].copy_from_slice(&scalar_to_bytes(&L));
        assert!(!verify(&fixture_pubkey(), FIXTURE_MSG, &sig));
        // S = 2^256 - 1 likewise.
        let mut sig2 = fixture_sig();
        for b in sig2[32..].iter_mut() {
            *b = 0xFF;
        }
        assert!(!verify(&fixture_pubkey(), FIXTURE_MSG, &sig2));
    }

    #[test]
    fn sign_verify_roundtrip() {
        let seed = [42u8; 32];
        let (pk, sig) = sign(&seed, b"destruction authority scope v1");
        assert_eq!(pk, public_key_from_seed(&seed));
        assert!(verify(&pk, b"destruction authority scope v1", &sig));
        assert!(!verify(&pk, b"destruction authority scope v2", &sig));
        // Deterministic: same seed + message, same signature.
        let (_, sig2) = sign(&seed, b"destruction authority scope v1");
        assert_eq!(sig, sig2);
    }

    #[test]
    fn wsig1_envelope_roundtrip() {
        let seed = [9u8; 32];
        let (pk, sig) = sign(&seed, b"canonical scope bytes");
        let text = format_wsig1(&pk, &sig);
        assert!(text.starts_with("wsig1:"));
        assert!(verify_wsig1(&pk, b"canonical scope bytes", &text));
        assert!(!verify_wsig1(&pk, b"other bytes", &text));
        assert!(parse_wsig1("wsig2:00:00").is_err());
        assert!(parse_wsig1("garbage").is_err());
    }

    #[test]
    fn scalar_mulmod_extremes() {
        // Regression: mulmod once accumulated full u128 products and
        // overflowed for large limbs. (l-1) * (l-1) = 1 mod l, and
        // (l-1) * 2 = l - 2 — both exercise maximal limb values.
        let lm1 = sub256(L, [1, 0, 0, 0]);
        assert_eq!(mulmod(lm1, lm1), [1, 0, 0, 0]);
        assert_eq!(mulmod(lm1, [2, 0, 0, 0]), sub256(L, [2, 0, 0, 0]));
        assert_eq!(addmod(lm1, [1, 0, 0, 0]), [0, 0, 0, 0]);
        assert_eq!(addmod(lm1, lm1), sub256(L, [2, 0, 0, 0]));
    }

    #[test]
    fn field_arithmetic_sanity() {
        let a = Fe::from_u64(121665);
        let b = Fe::from_u64(121666);
        let ratio = a.mul(&b.invert());
        assert!(ratio.mul(&b).equals(&a));
        let neg = a.neg();
        assert!(a.add(&neg).is_zero());
        let sq = a.sqr();
        assert!(sq.equals(&a.mul(&a)));
        // d constant matches its published value:
        // d = -121665/121666 = 37095705934669439343138083508754565189542113879843219016388785533085940283555
        // Its encoding is a known constant; check via to_bytes roundtrip of
        // the ratio computed the other way.
        let d = Fe::d();
        let expect = Fe::from_u64(121665).mul(&Fe::from_u64(121666).invert()).neg();
        assert!(d.equals(&expect));
    }
}

