//! Minimal arbitrary-precision signed integers.
//!
//! Magnitudes are little-endian base-1e9 limbs. Operations are intentionally
//! simple (schoolbook arithmetic) and are meant for language completeness
//! rather than cryptographic performance.

use std::cmp::Ordering;
use std::fmt;

const BASE: u64 = 1_000_000_000;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BigInt {
    negative: bool,
    limbs: Vec<u32>,
}

impl BigInt {
    pub fn zero() -> Self {
        BigInt {
            negative: false,
            limbs: Vec::new(),
        }
    }

    pub fn one() -> Self {
        BigInt {
            negative: false,
            limbs: vec![1],
        }
    }

    pub fn from_i64(value: i64) -> Self {
        if value == 0 {
            return Self::zero();
        }
        let negative = value < 0;
        let mut magnitude = value.unsigned_abs();
        let mut limbs = Vec::new();
        while magnitude > 0 {
            limbs.push((magnitude % BASE) as u32);
            magnitude /= BASE;
        }
        BigInt { negative, limbs }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("bigint: empty literal".to_string());
        }
        let (negative, digits) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text.strip_prefix('+').unwrap_or(text)),
        };
        if digits.is_empty() || !digits.chars().all(|ch| ch.is_ascii_digit()) {
            return Err(format!("bigint: invalid literal '{}'", text));
        }
        let mut limbs = Vec::new();
        let mut end = digits.len();
        while end > 0 {
            let start = end.saturating_sub(9);
            let chunk = &digits[start..end];
            limbs.push(chunk.parse::<u32>().map_err(|_| {
                format!("bigint: invalid literal '{}'", text)
            })?);
            end = start;
        }
        let mut value = BigInt { negative, limbs };
        value.normalize();
        Ok(value)
    }

    pub fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    pub fn is_negative(&self) -> bool {
        self.negative && !self.is_zero()
    }

    pub fn abs(&self) -> Self {
        BigInt {
            negative: false,
            limbs: self.limbs.clone(),
        }
    }

    pub fn neg(&self) -> Self {
        let mut value = self.clone();
        if !value.is_zero() {
            value.negative = !value.negative;
        }
        value
    }

    pub fn to_i64(&self) -> Option<i64> {
        if self.limbs.len() > 3 {
            return None;
        }
        let mut magnitude: u64 = 0;
        for limb in self.limbs.iter().rev() {
            magnitude = magnitude.checked_mul(BASE)?.checked_add(*limb as u64)?;
        }
        if self.negative {
            if magnitude == (i64::MAX as u64) + 1 {
                Some(i64::MIN)
            } else if magnitude <= i64::MAX as u64 {
                Some(-(magnitude as i64))
            } else {
                None
            }
        } else if magnitude <= i64::MAX as u64 {
            Some(magnitude as i64)
        } else {
            None
        }
    }

    pub fn to_f64(&self) -> f64 {
        let mut value = 0.0;
        for limb in self.limbs.iter().rev() {
            value = value * BASE as f64 + *limb as f64;
        }
        if self.negative {
            -value
        } else {
            value
        }
    }

    fn normalize(&mut self) {
        while self.limbs.last() == Some(&0) {
            self.limbs.pop();
        }
        if self.limbs.is_empty() {
            self.negative = false;
        }
    }

    fn cmp_abs(&self, other: &Self) -> Ordering {
        self.limbs
            .len()
            .cmp(&other.limbs.len())
            .then_with(|| self.limbs.iter().rev().cmp(other.limbs.iter().rev()))
    }

    fn add_abs(&self, other: &Self) -> Self {
        let mut limbs = Vec::with_capacity(self.limbs.len().max(other.limbs.len()) + 1);
        let mut carry = 0u64;
        for index in 0..self.limbs.len().max(other.limbs.len()) {
            let a = self.limbs.get(index).copied().unwrap_or(0) as u64;
            let b = other.limbs.get(index).copied().unwrap_or(0) as u64;
            let sum = a + b + carry;
            limbs.push((sum % BASE) as u32);
            carry = sum / BASE;
        }
        if carry > 0 {
            limbs.push(carry as u32);
        }
        BigInt {
            negative: false,
            limbs,
        }
    }

    fn sub_abs(&self, other: &Self) -> Self {
        // Requires |self| >= |other|.
        let mut limbs = Vec::with_capacity(self.limbs.len());
        let mut borrow = 0i64;
        for index in 0..self.limbs.len() {
            let a = self.limbs[index] as i64;
            let b = other.limbs.get(index).copied().unwrap_or(0) as i64;
            let mut value = a - b - borrow;
            if value < 0 {
                value += BASE as i64;
                borrow = 1;
            } else {
                borrow = 0;
            }
            limbs.push(value as u32);
        }
        let mut value = BigInt {
            negative: false,
            limbs,
        };
        value.normalize();
        value
    }

    fn mul_small(&self, small: u32) -> Self {
        if small == 0 || self.is_zero() {
            return Self::zero();
        }
        let mut limbs = Vec::with_capacity(self.limbs.len() + 1);
        let mut carry = 0u64;
        for limb in &self.limbs {
            let product = *limb as u64 * small as u64 + carry;
            limbs.push((product % BASE) as u32);
            carry = product / BASE;
        }
        while carry > 0 {
            limbs.push((carry % BASE) as u32);
            carry /= BASE;
        }
        BigInt {
            negative: false,
            limbs,
        }
    }

    fn add_small(&self, small: u32) -> Self {
        self.add_abs(&BigInt {
            negative: false,
            limbs: vec![small],
        })
    }

    pub fn add(&self, other: &Self) -> Self {
        if self.negative == other.negative {
            let mut value = self.add_abs(other);
            value.negative = self.negative;
            value.normalize();
            value
        } else {
            match self.cmp_abs(other) {
                Ordering::Greater => {
                    let mut value = self.sub_abs(other);
                    value.negative = self.negative;
                    value
                }
                Ordering::Less => {
                    let mut value = other.sub_abs(self);
                    value.negative = other.negative;
                    value
                }
                Ordering::Equal => Self::zero(),
            }
        }
    }

    pub fn sub(&self, other: &Self) -> Self {
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::zero();
        }
        let mut limbs = vec![0u32; self.limbs.len() + other.limbs.len()];
        for (i, a) in self.limbs.iter().enumerate() {
            let mut carry = 0u64;
            for (j, b) in other.limbs.iter().enumerate() {
                let index = i + j;
                let product = limbs[index] as u64 + *a as u64 * *b as u64 + carry;
                limbs[index] = (product % BASE) as u32;
                carry = product / BASE;
            }
            let mut index = i + other.limbs.len();
            while carry > 0 {
                let sum = limbs[index] as u64 + carry;
                limbs[index] = (sum % BASE) as u32;
                carry = sum / BASE;
                index += 1;
            }
        }
        let mut value = BigInt {
            negative: self.negative != other.negative,
            limbs,
        };
        value.normalize();
        value
    }

    pub fn div_rem(&self, other: &Self) -> Result<(Self, Self), String> {
        if other.is_zero() {
            return Err("division by zero".to_string());
        }
        if self.is_zero() {
            return Ok((Self::zero(), Self::zero()));
        }
        if self.cmp_abs(other) == Ordering::Less {
            return Ok((Self::zero(), self.clone()));
        }
        let mut quotient = vec![0u32; self.limbs.len()];
        let mut remainder = Self::zero();
        for index in (0..self.limbs.len()).rev() {
            remainder = remainder.mul_small(BASE as u32);
            remainder = remainder.add_small(self.limbs[index]);
            let mut low = 0u32;
            let mut high = BASE as u32 - 1;
            let mut best = 0u32;
            while low <= high {
                let mid = low + (high - low) / 2;
                let product = other.abs().mul_small(mid);
                match product.cmp_abs(&remainder) {
                    Ordering::Greater => {
                        if mid == 0 {
                            break;
                        }
                        high = mid - 1;
                    }
                    _ => {
                        best = mid;
                        if mid == BASE as u32 - 1 {
                            break;
                        }
                        low = mid + 1;
                    }
                }
            }
            if best > 0 {
                remainder = remainder.sub_abs(&other.abs().mul_small(best));
            }
            quotient[index] = best;
        }
        let mut quotient = BigInt {
            negative: self.negative != other.negative,
            limbs: quotient,
        };
        quotient.normalize();
        let mut remainder = remainder;
        remainder.negative = self.negative;
        remainder.normalize();
        Ok((quotient, remainder))
    }

    pub fn pow(&self, mut exponent: u32) -> Self {
        let mut base = self.clone();
        let mut result = Self::one();
        while exponent > 0 {
            if exponent & 1 == 1 {
                result = result.mul(&base);
            }
            exponent >>= 1;
            if exponent > 0 {
                base = base.mul(&base);
            }
        }
        result
    }

    pub fn cmp_value(&self, other: &Self) -> Ordering {
        match (self.negative, other.negative) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => self.cmp_abs(other),
            (true, true) => other.cmp_abs(self),
        }
    }
}

impl fmt::Display for BigInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_zero() {
            return write!(f, "0");
        }
        if self.negative {
            write!(f, "-")?;
        }
        let mut limbs = self.limbs.iter().rev();
        if let Some(first) = limbs.next() {
            write!(f, "{}", first)?;
        }
        for limb in limbs {
            write!(f, "{:09}", limb)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats() {
        assert_eq!(BigInt::parse("0").unwrap().to_string(), "0");
        assert_eq!(
            BigInt::parse("123456789012345678901234567890")
                .unwrap()
                .to_string(),
            "123456789012345678901234567890"
        );
        assert_eq!(BigInt::parse("-0012").unwrap().to_string(), "-12");
        assert!(BigInt::parse("12a").is_err());
    }

    #[test]
    fn arithmetic() {
        let a = BigInt::parse("12345678901234567890").unwrap();
        let b = BigInt::parse("9876543210").unwrap();
        assert_eq!(
            a.add(&b).to_string(),
            "12345678911111111100"
        );
        assert_eq!(a.sub(&b).to_string(), "12345678891358024680");
        assert_eq!(
            a.mul(&b).to_string(),
            "121932631124828532111263526900"
        );
        let (q, r) = a.div_rem(&b).unwrap();
        assert_eq!(q.to_string(), "1249999988");
        assert_eq!(r.to_string(), "7253086410");
    }

    #[test]
    fn signs_and_pow() {
        let a = BigInt::from_i64(-12);
        let b = BigInt::from_i64(5);
        assert_eq!(a.add(&b).to_string(), "-7");
        assert_eq!(a.sub(&b).to_string(), "-17");
        assert_eq!(a.mul(&b).to_string(), "-60");
        assert_eq!(BigInt::from_i64(10).pow(20).to_string(), "100000000000000000000");
    }
}
