use clocked_derive::Part;

pub struct Store;

#[derive(Part)]
#[part(clock = (), lent = Store)]
pub struct Sheet(#[part(lent = |s: &Store| s)] u8);

fn main() {}
