use crate::core_api::Signal;

pub struct Bell;
impl crate::Gong for Bell {
    fn tick(&self) {}
}

pub fn tune<T: Signal>() {}
