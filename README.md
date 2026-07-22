# serial-uint

Generic serial number arithmetic following [RFC 1982](https://datatracker.ietf.org/doc/html/rfc1982) semantics.

A serial number is a fixed-width unsigned integer whose operations *wrap around*. Its defining
difference from an ordinary integer is **comparison**: in the wraparound space `MAX` is the
predecessor of `0`, so `Serial(MAX) < Serial(0)`.

- `no_std` — depends only on `core`.
- Generic over `u8` / `u16` / `u32` / `u64` / `u128` / `usize`.
- Wraparound add / subtract with an offset.
- RFC 1982 wraparound comparison via `serial_cmp` and `precedes`. When two values are exactly half
  a cycle apart their ordering is undefined and `serial_cmp` returns `None`.
- Compare and test equality directly against the raw underlying value, in both directions.

## Usage

```rust
use serial_uint::Serial;

let a = Serial::<u8>::new(250);
let b = a + 10; // wraparound: 250 + 10 = 4
assert_eq!(b.value(), 4);

// wraparound comparison: a precedes b
assert!(a.precedes(b));

// MAX is the predecessor of 0
assert!(Serial::<u8>::new(u8::MAX).precedes(Serial::new(0)));

// compare directly against a raw value (also wraparound)
assert_eq!(a.serial_cmp_value(4), Some(core::cmp::Ordering::Less));

// exactly half a cycle apart -> undefined ordering
assert_eq!(Serial::<u8>::new(0).serial_cmp_value(128), None);
```

## Semantics

For two serial numbers, let `d = (other - self) mod 2^BITS`:

| `d`               | result        |
|-------------------|---------------|
| `0`               | equal         |
| `0 < d < HALF`    | `self < other`|
| `d == HALF`       | undefined (`None`) |
| `d > HALF`        | `self > other`|

where `HALF = 2^(BITS-1)`. This relation is intentionally exposed as methods rather than
`PartialOrd`: over the entire number space it is not transitive, so it cannot satisfy Rust's
`PartialOrd` contract. Only compare serial numbers known to be within half a cycle of each other.

Per RFC 1982 the largest valid addend is `HALF - 1`. The `+` and `+=` operators reject larger
offsets in every build. Use `checked_add` to handle invalid offsets without panicking, or
`wrapping_add` when unrestricted integer wraparound is explicitly intended.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
