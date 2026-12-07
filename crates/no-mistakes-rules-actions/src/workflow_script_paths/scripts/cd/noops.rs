use super::{cd_operand, CdOperand, Command, DirectoryHistory, WorkingDir};

pub(in super::super) fn directory_noop(name: &str, command: &Command, at: usize) -> bool {
    match name {
        "cd" => {
            matches!(cd_operand(command, at), CdOperand::Path(raw) if matches!(raw.as_str(), "." | "./"))
        }
        "pushd" => {
            let args = &command.words[at + 1..];
            matches!(args, [flag] | [flag, _] if flag.text == "-n")
                && args.get(1).is_none_or(|marker| marker.text == "--")
        }
        _ => false,
    }
}

impl DirectoryHistory {
    pub(super) fn apply_noop(
        &mut self,
        name: &str,
        dir: &WorkingDir,
        command: &Command,
        at: usize,
        conditional: bool,
    ) -> bool {
        if !directory_noop(name, command, at) {
            return false;
        }
        if name == "cd" {
            self.previous = Some(if !conditional || self.previous.as_ref() == Some(dir) {
                dir.clone()
            } else {
                WorkingDir::Dynamic("conditional cd".into())
            });
        }
        true
    }
}
