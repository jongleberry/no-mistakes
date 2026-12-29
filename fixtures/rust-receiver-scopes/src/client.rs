use crate::{Parser, Reader};

pub fn foreign(p: Parser, s: String) {
    p.parse();
    let _ = "1".parse::<u32>();
    let _ = s.parse::<u32>();
    crate::parse();
}

pub struct Wrapper {
    inner: Reader,
}

pub fn shadow(p: Parser, readers: Vec<Reader>, mut options: Vec<Reader>) {
    p.read();
    let typed = |p: Reader| p.read();
    typed(Reader);
    readers.iter().for_each(|p| p.read());
    for p in readers {
        p.read();
    }
    match options.pop() {
        Some(p)
            if {
                p.read();
                true
            } =>
        {
            p.read()
        }
        _ => p.read(),
    }
    if let Some(p) = options.pop() {
        p.read();
    } else {
        p.read();
    }
    while let Some(p) = options.pop() {
        p.read();
    }
    {
        let (p, _) = (Reader, ());
        p.read();
    }
    {
        let Wrapper { inner: p } = Wrapper { inner: Reader };
        p.read();
    }
    {
        let [p] = [Reader];
        p.read();
    }
    [(Reader, ())].into_iter().for_each(|(p, _)| p.read());

    p.read();
}

pub fn parameter(Wrapper { inner: p }: Wrapper) {
    p.read();
}

pub fn nested_scopes(p: Parser, item: Result<Reader, Reader>) {
    match item {
        Ok(p) | Err(p) => p.read(),
    }
    for p in {
        p.read();
        [Reader]
    } {
        p.read();
    }
    if let Some(p) = Some(Reader)
        && {
            p.read();
            true
        }
    {
        p.read();
    }
    p.read();
    let Some(p) = Some(Reader) else {
        p.read();
        return;
    };
    p.read();
}
