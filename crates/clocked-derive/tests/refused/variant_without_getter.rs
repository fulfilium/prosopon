use clocked_derive::Part;

pub struct Store;

#[derive(Part)]
#[part(clock = (), lent = Store)]
pub enum Mode {
    #[part(lent = |s: &Store| s)]
    Editing(u8),
    Counting(u8),
}

fn main() {}
