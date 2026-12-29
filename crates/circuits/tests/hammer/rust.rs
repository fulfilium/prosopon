//! What the hammer in Rust did, to the bit.
//!
//! Made once, outside this repository, by a program that has `crates/strings/src/contact.rs` and `math.rs` of
//! `fulfilium/flooper` at the revision 8a5b762, unchanged. It gives one hammer to a group of eight modes at 48,000 samples a
//! second, the way `key.rs` there does: a mass of 0.009, a felt of 1.0e9 with the exponent 2.5, and a string of 0.006. The
//! mode `n` turns by `220 * (n + 1)` a second and keeps 0.9998 of itself, and the hammer touches it by
//! `sin((n + 1) * 0.377) * sqrt(2 / 0.006)`. The factors are here as bits, because the sine of each platform is its own.

/// `[mass, root, half, give]`: what the hammer and the string at the place that it touches are made of.
pub const FELT: [u64; 4] = [
    0x3f82_6e97_8d4f_df3b,
    0x40e4_6d20_0ade_4cab,
    0x3fe8_0000_0000_0000,
    0x4095_b10b_6eb7_7dbc,
];
/// How much of a second a sample is.
pub const SECOND: u64 = 0x3ef5_d867_c3ec_e2a5;
pub const COS: [u32; 8] = [
    0x3f7f_d7ba,
    0x3f7f_863e,
    0x3f7e_fe84,
    0x3f7e_40a8,
    0x3f7d_4cd2,
    0x3f7c_2336,
    0x3f7a_c414,
    0x3f79_2fb5,
];
pub const SIN: [u32; 8] = [
    0x3ceb_d538,
    0x3d6b_bc2f,
    0x3db0_addc,
    0x3deb_581e,
    0x3e12_e835,
    0x3e30_052b,
    0x3e4c_fcc3,
    0x3e69_c8d7,
];
pub const TOUCH: [u32; 8] = [
    0x40d7_13b2,
    0x4147_f908,
    0x4184_28fc,
    0x4191_c57e,
    0x418a_e89f,
    0x4161_1246,
    0x410c_b69d,
    0x4012_5dc9,
];

/// How fast the hammer is when it leaves the hand, and at which sample. At the third it still flies from the second.
pub const STRIKES: [(usize, f32); 4] = [(10, 3.0), (3_000, 0.4), (3_040, 7.5), (30_000, 1.0)];
pub const SAMPLES: usize = 48_000;
/// The SHA-256 of all samples, each as its four bytes, the lowest first.
pub const DIGEST: [u8; 32] = [
    0x0f, 0xf3, 0xd0, 0x4b, 0x28, 0x36, 0x46, 0xf8, 0xf8, 0xba, 0x98, 0x77, 0x48, 0xde, 0xb9, 0xb8,
    0xe3, 0xcc, 0x97, 0x08, 0xbe, 0xf0, 0x01, 0xa8, 0xd1, 0x5f, 0x32, 0xaf, 0x02, 0x6f, 0x40, 0x42,
];
/// The samples from the first strike on, all in contact, for a failure to say where it began.
pub const CONTACT: [u32; 24] = [
    0x0000_0000,
    0x361b_3841,
    0x3805_9439,
    0x3927_4fd2,
    0x3a06_ec1e,
    0x3aa9_0fe4,
    0x3b33_75b3,
    0x3ba9_2888,
    0x3c11_aa3e,
    0x3c69_70c3,
    0x3cb0_4576,
    0x3cfd_27d6,
    0x3d2e_1192,
    0x3d66_7585,
    0x3d93_86f8,
    0x3db7_54db,
    0x3ddd_d8c9,
    0x3e03_1229,
    0x3e17_9bca,
    0x3e2c_08d5,
    0x3e3f_df80,
    0x3e52_b26d,
    0x3e64_2527,
    0x3e73_ef51,
];
