//! Serial Number arithmetic following [RFC 1982](https://datatracker.ietf.org/doc/html/rfc1982) semantics.
//!
//! A serial number is a fixed-width unsigned integer whose operations "wrap around" (wraparound).
//! Its biggest difference from an ordinary integer is **comparison**: in the wraparound space `MAX`
//! is the predecessor of `0`, so `Serial(MAX) < Serial(0)`.
//!
//! - Add / subtract an offset: `Serial + T` / `Serial - T`, both wraparound operations.
//! - Wraparound comparison via [`Serial::serial_cmp`]. When two serial numbers are exactly half a
//!   cycle apart, their ordering is undefined and the method returns `None`.
//!
//! Generics support `u8` / `u16` / `u32` / `u64` / `u128` / `usize`.

#![no_std]

use core::cmp::Ordering;
use core::fmt;
use core::ops::{Add, AddAssign, Sub, SubAssign};

/// An unsigned integer type that can serve as the underlying storage for a serial number.
///
/// Implemented for `u8`/`u16`/`u32`/`u64`/`u128`/`usize`. This trait is sealed so that the serial
/// arithmetic invariants cannot be violated by external implementations.
mod private {
    pub trait Sealed {}
}

pub trait SerialPrimitive: private::Sealed + Copy + Ord {
    /// The "half cycle" size of the wraparound space, i.e. `2^(BITS-1)`.
    ///
    /// Per RFC 1982 the largest valid addend is `HALF - 1`; `HALF` itself already lies in the
    /// "undefined" region. It is also the dividing point that distinguishes the
    /// "front half / back half" of a cycle during comparison.
    const HALF: Self;
    /// Wraparound addition.
    fn wrapping_add(self, rhs: Self) -> Self;
    /// Wraparound subtraction.
    fn wrapping_sub(self, rhs: Self) -> Self;
}

macro_rules! impl_serial_primitive {
    ($($t:ty),+ $(,)?) => {$(
        impl SerialPrimitive for $t {
            const HALF: Self = 1 << (<$t>::BITS - 1);
            #[inline]
            fn wrapping_add(self, rhs: Self) -> Self { <$t>::wrapping_add(self, rhs) }
            #[inline]
            fn wrapping_sub(self, rhs: Self) -> Self { <$t>::wrapping_sub(self, rhs) }
        }

        impl private::Sealed for $t {}

        /// Compare equality directly against the underlying raw value: `raw == serial`.
        impl PartialEq<Serial<$t>> for $t {
            #[inline]
            fn eq(&self, other: &Serial<$t>) -> bool {
                *self == other.0
            }
        }

    )+};
}

impl_serial_primitive!(u8, u16, u32, u64, u128, usize);

/// A wraparound serial number.
///
/// # Example
///
/// ```
/// use serial_uint::Serial;
///
/// let a = Serial::<u8>::new(250);
/// let b = a + 10; // wraparound: 250 + 10 = 4
/// assert_eq!(b.value(), 4);
/// assert!(a.precedes(b)); // wraparound comparison: a precedes b
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Serial<T>(T);

impl<T: SerialPrimitive> Serial<T> {
    /// Constructs a serial number from a raw value.
    #[inline]
    pub const fn new(value: T) -> Self {
        Serial(value)
    }

    /// Returns the underlying raw value.
    #[inline]
    pub const fn value(self) -> T {
        self.0
    }

    /// Returns the underlying raw value.
    #[inline]
    pub const fn into_inner(self) -> T {
        self.0
    }

    /// The forward wraparound distance from `self` to `other`, i.e. `other - self` (wraparound).
    ///
    /// The result lies in `[0, MAX]` and is always non-negative. For example, for `u8` the distance
    /// from `250` to `4` is `10`.
    #[inline]
    pub fn distance_to(self, other: Self) -> T {
        other.0.wrapping_sub(self.0)
    }

    /// Returns whether `self` precedes `other` (in the wraparound sense).
    ///
    /// Returns `false` when the two are exactly half a cycle apart and their ordering is undefined.
    #[inline]
    pub fn precedes(self, other: Self) -> bool {
        matches!(self.serial_cmp(other), Some(Ordering::Less))
    }

    /// Compares two serial numbers using RFC 1982 semantics.
    ///
    /// This is an explicit method instead of a `PartialOrd` implementation because serial-number
    /// ordering is not transitive across the entire number space. Values exactly half a cycle
    /// apart have undefined ordering and return `None`.
    #[inline]
    pub fn serial_cmp(self, other: Self) -> Option<Ordering> {
        if self.0 == other.0 {
            return Some(Ordering::Equal);
        }
        let d = other.0.wrapping_sub(self.0);
        if d == T::HALF {
            None
        } else if d < T::HALF {
            Some(Ordering::Less)
        } else {
            Some(Ordering::Greater)
        }
    }

    /// Compares this serial number with a raw value using RFC 1982 semantics.
    #[inline]
    pub fn serial_cmp_value(self, other: T) -> Option<Ordering> {
        self.serial_cmp(Serial(other))
    }

    /// Adds a valid RFC 1982 offset, returning `None` when the offset is at least half a cycle.
    #[inline]
    pub fn checked_add(self, rhs: T) -> Option<Self> {
        (rhs < T::HALF).then(|| Serial(self.0.wrapping_add(rhs)))
    }

    /// Adds any offset with unconditional wraparound semantics.
    #[inline]
    pub fn wrapping_add(self, rhs: T) -> Self {
        Serial(self.0.wrapping_add(rhs))
    }

    /// Subtracts any offset with unconditional wraparound semantics.
    #[inline]
    pub fn wrapping_sub(self, rhs: T) -> Self {
        Serial(self.0.wrapping_sub(rhs))
    }
}

impl<T: SerialPrimitive> From<T> for Serial<T> {
    #[inline]
    fn from(value: T) -> Self {
        Serial(value)
    }
}

/// Forwards to the underlying value's `Display`, so a serial number prints just like its raw value.
impl<T: SerialPrimitive + fmt::Display> fmt::Display for Serial<T> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Compare equality directly against the underlying raw value: `serial == raw`.
impl<T: SerialPrimitive> PartialEq<T> for Serial<T> {
    #[inline]
    fn eq(&self, other: &T) -> bool {
        self.0 == *other
    }
}

impl<T: SerialPrimitive> Add<T> for Serial<T> {
    type Output = Serial<T>;
    /// Adds an offset (wraparound).
    ///
    /// Per RFC 1982 the addend must be in `[0, HALF - 1]`; larger values are undefined. This is
    /// checked in every build. Use [`Serial::wrapping_add`] when unrestricted wraparound is wanted.
    #[inline]
    fn add(self, rhs: T) -> Serial<T> {
        self.checked_add(rhs)
            .expect("addend must be < HALF per RFC 1982")
    }
}

impl<T: SerialPrimitive> Sub<T> for Serial<T> {
    type Output = Serial<T>;
    /// Subtracts an offset (wraparound).
    #[inline]
    fn sub(self, rhs: T) -> Serial<T> {
        self.wrapping_sub(rhs)
    }
}

impl<T: SerialPrimitive> AddAssign<T> for Serial<T> {
    #[inline]
    fn add_assign(&mut self, rhs: T) {
        *self = self
            .checked_add(rhs)
            .expect("addend must be < HALF per RFC 1982");
    }
}

impl<T: SerialPrimitive> SubAssign<T> for Serial<T> {
    #[inline]
    fn sub_assign(&mut self, rhs: T) {
        *self = self.wrapping_sub(rhs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_wraps_around() {
        let a = Serial::<u8>::new(250);
        assert_eq!((a + 10).value(), 4);
        assert_eq!((a + 5).value(), 255);
        assert_eq!((a + 6).value(), 0);
    }

    #[test]
    fn sub_wraps_around() {
        let a = Serial::<u8>::new(4);
        assert_eq!((a - 10).value(), 250);
        assert_eq!((a - 4).value(), 0);
        assert_eq!((a - 5).value(), 255);
    }

    #[test]
    fn add_assign_sub_assign() {
        let mut a = Serial::<u32>::new(u32::MAX);
        a += 1;
        assert_eq!(a.value(), 0);
        a -= 1;
        assert_eq!(a.value(), u32::MAX);
    }

    #[test]
    fn ordering_basic() {
        let a = Serial::<u32>::new(1);
        let b = Serial::<u32>::new(2);
        assert_eq!(a.serial_cmp(b), Some(Ordering::Less));
        assert_eq!(b.serial_cmp(a), Some(Ordering::Greater));
        assert_eq!(a, Serial::<u32>::new(1));
    }

    #[test]
    fn ordering_wraps_around() {
        // MAX is the predecessor of 0
        let max = Serial::<u8>::new(u8::MAX);
        let zero = Serial::<u8>::new(0);
        assert!(max.precedes(zero));
        assert_eq!(zero.serial_cmp(max), Some(Ordering::Greater));

        // 250 precedes 4 (difference 10, less than the half cycle 128)
        let a = Serial::<u8>::new(250);
        let b = Serial::<u8>::new(4);
        assert!(a.precedes(b));
    }

    #[test]
    fn ordering_undefined_at_half() {
        // Exactly half a cycle apart -> undefined
        let a = Serial::<u8>::new(0);
        let b = Serial::<u8>::new(128);
        assert_eq!(a.serial_cmp(b), None);
        assert_eq!(b.serial_cmp(a), None);
        assert!(!a.precedes(b));
    }

    #[test]
    fn distance_to_is_forward_and_nonnegative() {
        let a = Serial::<u8>::new(250);
        let b = Serial::<u8>::new(4);
        assert_eq!(a.distance_to(b), 10);
        assert_eq!(b.distance_to(a), 246);
    }

    #[test]
    fn eq_with_raw_value_both_directions() {
        let a = Serial::<u32>::new(42);
        // Forward: serial compared against raw value
        assert!(a == 42);
        assert!(a != 7);
        // Reverse: raw value compared against serial
        assert!(42u32 == a);
        assert!(7u32 != a);
        // Different widths
        assert!(Serial::<u8>::new(255) == 255u8);
        assert!(0u16 != Serial::<u16>::new(1));
    }

    #[test]
    fn compare_with_raw_value() {
        let a = Serial::<u8>::new(250);
        assert_eq!(a.serial_cmp_value(4), Some(Ordering::Less));
        assert_eq!(a.serial_cmp_value(200), Some(Ordering::Greater));
        assert_eq!(
            Serial::<u8>::new(u8::MAX).serial_cmp_value(0),
            Some(Ordering::Less)
        );
    }

    #[test]
    fn compare_with_raw_value_undefined_at_half() {
        let a = Serial::<u8>::new(0);
        assert_eq!(a.serial_cmp_value(128), None);
    }

    #[test]
    fn works_across_widths() {
        assert!(Serial::<u16>::new(u16::MAX).precedes(Serial::new(0)));
        assert!(Serial::<u64>::new(u64::MAX).precedes(Serial::new(0)));
        assert_eq!((Serial::<u128>::new(u128::MAX) + 1).value(), 0);
    }

    #[test]
    fn checked_and_wrapping_add_have_explicit_boundaries() {
        let zero = Serial::<u8>::new(0);
        assert_eq!(zero.checked_add(127), Some(Serial::new(127)));
        assert_eq!(zero.checked_add(128), None);
        assert_eq!(zero.checked_add(u8::MAX), None);
        assert_eq!(zero.wrapping_add(u8::MAX), Serial::new(u8::MAX));
    }

    #[test]
    #[should_panic(expected = "addend must be < HALF")]
    fn add_operator_rejects_invalid_offset_in_every_build() {
        let _ = Serial::<u8>::new(0) + 128;
    }

    #[test]
    fn u8_comparison_matches_rfc_formula_exhaustively() {
        for raw_a in u8::MIN..=u8::MAX {
            for raw_b in u8::MIN..=u8::MAX {
                let a = Serial::new(raw_a);
                let b = Serial::new(raw_b);
                let distance = raw_b.wrapping_sub(raw_a);
                let expected = match distance {
                    0 => Some(Ordering::Equal),
                    128 => None,
                    1..=127 => Some(Ordering::Less),
                    _ => Some(Ordering::Greater),
                };
                assert_eq!(a.serial_cmp(b), expected);
                assert_eq!(a.distance_to(b), distance);
            }
        }
    }

    #[test]
    fn conversions_expose_the_inner_value() {
        let serial = Serial::from(42u16);
        assert_eq!(serial.into_inner(), 42);
    }
}
