//! The two operations on the exponent of a number. Each has a value for every number, because the run works out
//! both sides of a choice.

/// The power of two in `x`: the eleven bits of its exponent, less 1023. It is -1023 for a zero and for a number below the
/// normal ones, and 1024 for an infinity and for NaN.
#[must_use]
pub fn exponent(x: f64) -> f64 {
    let [first, second, ..] = x.to_be_bytes();
    f64::from((u16::from_be_bytes([first, second]) >> 4) & 0x7ff) - 1023.0
}

/// `x` times two to the largest whole number that is not above `n`, rounded once. It is NaN when either is.
#[must_use]
pub fn scale(x: f64, n: f64) -> f64 {
    const UP: f64 = power(1023);
    // It leaves 53 bits, so a product that is not exact is followed by one that gives zero, and nothing is rounded twice.
    const DOWN: f64 = power(-969);
    if n.is_nan() {
        return n;
    }
    // From the smallest number to an infinity is 2098 powers of two.
    let (mut scaled, mut left) = (x, n.floor().clamp(-2200.0, 2200.0));
    while left > 1023.0 {
        (scaled, left) = (scaled * UP, left - 1023.0);
    }
    while left < -1022.0 {
        (scaled, left) = (scaled * DOWN, left + 969.0);
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a whole number from -1022 to 1023"
    )]
    let left = left as i64;
    scaled * power(left)
}

/// Two to the `n`, for an `n` from -1022 to 1023.
const fn power(n: i64) -> f64 {
    f64::from_bits((n + 1023).cast_unsigned() << 52)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{exponent, scale};

    /// `x` times two to the `n`, for an `x` that is not below zero, in whole numbers: it counts in the smallest number,
    /// and a half goes to the even one.
    fn exact(x: f64, n: i64) -> f64 {
        let (bits, fraction) = (x.to_bits(), x.to_bits() & ((1 << 52) - 1));
        let (mantissa, shift) = match bits >> 52 {
            0 => (fraction, 0),
            exponent => (fraction | (1 << 52), exponent.cast_signed() - 1),
        };
        let (length, up) = (i64::from(64 - mantissa.leading_zeros()), shift + n);
        f64::from_bits(match (length, length + up) {
            (0, _) | (_, ..0) => 0,
            (_, longest @ 54..) if longest - 52 >= 2047 => f64::INFINITY.to_bits(),
            (_, longest @ 54..) => {
                (((longest - 53) << 52).cast_unsigned()) + (mantissa << (53 - length))
            }
            _ if up >= 0 => mantissa << up,
            _ => {
                let (whole, rest) = (mantissa >> -up, mantissa & ((1 << -up) - 1));
                let half = 1 << (-up - 1);
                whole + u64::from(rest > half || (rest == half && whole % 2 == 1))
            }
        })
    }

    fn positive() -> impl Strategy<Value = f64> {
        let bits = prop_oneof![0..0x7ff0_0000_0000_0000_u64, 0..1_u64 << 54, 1..64_u64];
        // Few bits at the end, so that a half is as likely as the rest.
        (bits, 0..53).prop_map(|(bits, zeros)| f64::from_bits(bits >> zeros << zeros))
    }

    #[test]
    fn every_number_has_an_exponent_and_a_scale() {
        for (x, power) in [
            (0.0, -1023.0),
            (5.0e-324, -1023.0),
            (3.0, 1.0),
            (f64::INFINITY, 1024.0),
            (f64::NAN, 1024.0),
        ] {
            let bits = [exponent(x), exponent(-x)].map(f64::to_bits);
            assert_eq!(bits, [f64::to_bits(power); 2], "{x}");
        }
        for (x, n, scaled) in [
            (-1.0, f64::INFINITY, f64::NEG_INFINITY),
            (-1.0, f64::NEG_INFINITY, -0.0),
            (-0.0, f64::INFINITY, -0.0),
            (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY),
        ] {
            assert_eq!(scale(x, n).to_bits(), f64::to_bits(scaled), "{x} by {n}");
        }
        assert!(scale(f64::NAN, 1.0).is_nan() && scale(1.0, f64::NAN).is_nan());
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(20_000))]

        #[test]
        fn scale_rounds_once(x in positive(), near in -1085_i32..1030, any in -2300_i32..2300, part in 0.0..1.0) {
            #[expect(clippy::cast_possible_truncation, reason = "the exponent is a whole number")]
            for n in [near - exponent(x) as i32, any] {
                let scaled = scale(x, f64::from(n) + part);
                prop_assert_eq!(scaled.to_bits(), exact(x, n.into()).to_bits(), "{} by {}", x, n);
                prop_assert_eq!(scale(-x, n.into()).to_bits(), (-scaled).to_bits());
            }
        }

        #[test]
        fn a_number_less_its_exponent_is_from_one_to_two(bits in f64::MIN_POSITIVE.to_bits()..f64::INFINITY.to_bits()) {
            let x = f64::from_bits(bits);
            prop_assert!((1.0..2.0).contains(&scale(x, -exponent(x))));
        }
    }
}
