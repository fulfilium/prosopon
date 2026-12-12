use clocked_derive::Part;

pub struct Store;

#[derive(Part)]
#[part(clock = (), lent = Store)]
pub union Sheet {
    count: u8,
}

fn main() {}
