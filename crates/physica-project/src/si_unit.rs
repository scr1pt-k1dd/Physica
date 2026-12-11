//! Bounded dimensional check of canonical SI unit expressions at export.
//! No value conversion: accepted atoms are SI base units, rad, 1, and the
//! derived symbols below. Grammar: products/quotients, parentheses and signed
//! integer powers. No implicit multiplication, prefixes, coefficients or code.
use physica_core::Dimension;

pub(crate) fn matches(unit: &str, dimension: Dimension) -> bool {
    if unit.is_empty() || unit.len() > 128 {
        return false;
    }
    // Retain the established pendulum spelling m/s² without changing persisted metadata.
    let canonical = unit.replace('²', "^2").replace('³', "^3");
    let mut parser = Parser {
        bytes: canonical.as_bytes(),
        offset: 0,
    };
    parser
        .expression(0)
        .is_some_and(|d| d == dimension.0.map(i16::from) && parser.offset == parser.bytes.len())
}
struct Parser<'a> {
    bytes: &'a [u8],
    offset: usize,
}
impl Parser<'_> {
    fn take(&mut self, c: u8) -> bool {
        if self.bytes.get(self.offset) == Some(&c) {
            self.offset += 1;
            true
        } else {
            false
        }
    }
    fn expression(&mut self, depth: usize) -> Option<[i16; 7]> {
        if depth > 8 {
            return None;
        }
        let mut result = self.factor(depth)?;
        while let Some(&op) = self.bytes.get(self.offset) {
            if op != b'*' && op != b'/' {
                break;
            }
            self.offset += 1;
            let right = self.factor(depth)?;
            let sign = if op == b'*' { 1 } else { -1 };
            for i in 0..7 {
                result[i] = result[i].checked_add(right[i].checked_mul(sign)?)?;
            }
        }
        Some(result)
    }
    fn factor(&mut self, depth: usize) -> Option<[i16; 7]> {
        let mut d = if self.take(b'(') {
            let d = self.expression(depth + 1)?;
            if !self.take(b')') {
                return None;
            }
            d
        } else {
            let start = self.offset;
            while self
                .bytes
                .get(self.offset)
                .is_some_and(u8::is_ascii_alphabetic)
            {
                self.offset += 1;
            }
            if start == self.offset && self.take(b'1') {
                [0; 7]
            } else {
                match self.bytes.get(start..self.offset)? {
                    b"m" => [1, 0, 0, 0, 0, 0, 0],
                    b"kg" => [0, 1, 0, 0, 0, 0, 0],
                    b"s" => [0, 0, 1, 0, 0, 0, 0],
                    b"A" => [0, 0, 0, 1, 0, 0, 0],
                    b"K" => [0, 0, 0, 0, 1, 0, 0],
                    b"mol" => [0, 0, 0, 0, 0, 1, 0],
                    b"cd" => [0, 0, 0, 0, 0, 0, 1],
                    b"rad" => [0; 7],
                    b"Hz" => [0, 0, -1, 0, 0, 0, 0],
                    b"N" => [1, 1, -2, 0, 0, 0, 0],
                    b"J" => [2, 1, -2, 0, 0, 0, 0],
                    b"W" => [2, 1, -3, 0, 0, 0, 0],
                    b"Pa" => [-1, 1, -2, 0, 0, 0, 0],
                    b"C" => [0, 0, 1, 1, 0, 0, 0],
                    b"V" => [2, 1, -3, -1, 0, 0, 0],
                    b"T" => [0, 1, -2, -1, 0, 0, 0],
                    b"H" => [2, 1, -2, -2, 0, 0, 0],
                    b"F" => [-2, -1, 4, 2, 0, 0, 0],
                    b"Ohm" => [2, 1, -3, -2, 0, 0, 0],
                    _ => return None,
                }
            }
        };
        if self.take(b'^') {
            let sign = if self.take(b'-') {
                -1
            } else {
                self.take(b'+');
                1
            };
            let start = self.offset;
            let mut exponent = 0_i16;
            while let Some(c) = self.bytes.get(self.offset).filter(|c| c.is_ascii_digit()) {
                exponent = exponent.checked_mul(10)?.checked_add((c - b'0') as i16)?;
                self.offset += 1;
                if exponent > 12 {
                    return None;
                }
            }
            if start == self.offset {
                return None;
            }
            for x in &mut d {
                *x = x.checked_mul(sign * exponent)?;
            }
        }
        Some(d)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn physical_compound_units_and_hostile_expressions_are_dimension_checked() {
        for (unit, d) in [
            ("N*m/rad", Dimension::energy()),
            ("m/s²", Dimension::acceleration()),
            ("m^3/(kg*s^2)", Dimension([3, -1, -2, 0, 0, 0, 0])),
            ("kg*m^2/s", Dimension([2, 1, -1, 0, 0, 0, 0])),
            ("s^-1", Dimension::inverse_time()),
        ] {
            assert!(matches(unit, d), "{unit}");
        }
        for unit in [
            "s",
            "cm",
            "m/s/",
            "m^99999",
            "m^",
            "((((((((((m))))))))))",
            "m;exit",
            "m**s",
        ] {
            assert!(!matches(unit, Dimension::LENGTH), "{unit}");
        }
        assert!(!matches("m/s^2", Dimension::LENGTH));
    }
}
