mod left { pub struct Reader; }
mod right { pub struct Reader; }
impl left::Reader {
    fn read(&self) -> bool {
        false
    }
}
impl right::Reader {
    fn read(&self) -> bool {
        false
    }
}
trait Load { fn load(&self) -> bool; }
impl Load for left::Reader {
    fn load(&self) -> bool {
        true
    }
}
impl Load for right::Reader {
    fn load(&self) -> bool {
        true
    }
}
impl Load for &left::Reader {
    fn load(&self) -> bool {
        return false;
    }
}
impl Load for &right::Reader {
    fn load(&self) -> bool {
        return false;
    }
}
