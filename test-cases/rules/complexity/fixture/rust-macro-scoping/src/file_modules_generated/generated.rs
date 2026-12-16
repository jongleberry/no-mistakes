macro_rules! make_json_shadow {
    () => {
        macro_rules! json {
            ($($tokens:tt)*) => { 0 };
        }
    };
}

make_json_shadow!();
