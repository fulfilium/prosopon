use clocked_derive::Part;

pub struct Store;

#[derive(Part)]
#[part(clock = (), lent = Store, colour = Red)]
pub struct Sheet {
    #[part(lent = |s: &Store| s)]
    count: u8,
}

fn main() {}
