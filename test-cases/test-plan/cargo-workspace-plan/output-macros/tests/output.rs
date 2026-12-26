use std::fmt::Write;

#[test]
fn output() {
    let mut text = String::new();
    write!(text, "{}", subject::value()).unwrap();
    core::writeln!(text).unwrap();
    print!("{}", text);
    std::println!();
    eprint!("{n}", n = 1,);
    eprintln!();
    println!("{}", core::format_args!("{}", 42));
    let _ = format_args!("hello");
}

fn failures() {
    match subject::value() {
        1 => panic!(),
        2 => todo!(),
        3 => unimplemented!(),
        4 => unreachable!(),
        _ => std::panic!("unexpected {}", subject::value()),
    }
}
