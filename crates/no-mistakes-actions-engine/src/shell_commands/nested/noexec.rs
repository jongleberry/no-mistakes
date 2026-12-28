use super::Word;

pub(super) fn shell_noexec(args: &[Word]) -> bool {
    let mut no_exec = false;
    let mut index = 0;
    while let Some(word) = args.get(index) {
        let text = word.text();
        if text == "--" || text == "-" || !text.starts_with(['-', '+']) {
            break;
        }
        if !text.starts_with("--") {
            if text.starts_with('-') {
                no_exec |= text.contains('n');
            } else if text.contains('n') {
                no_exec = false;
            }
            if text.ends_with(['o', 'O']) {
                if args
                    .get(index + 1)
                    .is_some_and(|option| option.text() == "noexec")
                {
                    no_exec = text.starts_with('-');
                }
                index += 1;
            }
        }
        index += 1;
    }
    no_exec
}
