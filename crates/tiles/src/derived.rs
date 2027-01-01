//! What `#[derive(Applications)]` writes calls of.

use super::application::Application;

/// The page that `named` gave this address; `None` for an address of another application.
#[must_use]
pub fn unnamed<A: Application>(address: &str) -> Option<A> {
    A::parse(address.strip_prefix('/')?.strip_prefix(A::NAME)?)
}

/// Whether `name` is one that `Application::NAME` may be.
#[must_use]
pub const fn is_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    let mut k = 0;
    while k < bytes.len() {
        if !bytes[k].is_ascii_alphanumeric() && bytes[k] != b'-' {
            return false;
        }
        k += 1;
    }
    !bytes.is_empty()
}

/// Whether neither of two names begins the other.
#[must_use]
pub const fn apart(one: &str, two: &str) -> bool {
    let (one, two) = (one.as_bytes(), two.as_bytes());
    let mut k = 0;
    while k < one.len() && k < two.len() {
        if one[k] != two[k] {
            return true;
        }
        k += 1;
    }
    false
}
