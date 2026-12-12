use clocked_derive::Part;

pub struct Store {
    pub step: u32,
}

#[derive(Part)]
#[part(clock = (), lent = Store)]
pub struct Sheet {
    #[part(lent = |s: &Store| &s.step)]
    count: u8,
    draft: u8,
}

fn main() {}
