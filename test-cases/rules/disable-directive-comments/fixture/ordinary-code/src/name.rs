pub const NAME: &'static str = "orders";

pub struct View<'a>(&'a str);

impl View<'_> {
    pub fn pick(&self, open: bool) -> u8 { // no-mistakes-disable-line complexity: two states
        if open { 1 } else { 2 }
    }
}

#[inline] pub fn choose(open: bool) -> u8 { if open { 1 } else { 2 } } // no-mistakes-disable-line complexity: two states

pub fn one() -> u8 { // no-mistakes-disable-line complexity: no longer needed
    1
}

pub fn text(open: bool) -> &'static str { if open { "// no-mistakes-disable-line complexity: an example" } else { "" } }
