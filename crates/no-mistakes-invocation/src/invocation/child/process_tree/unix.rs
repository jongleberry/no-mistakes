use super::{configure_process_group, signals, ProcessTree};
use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};

impl ProcessTree {
    pub(crate) fn spawn(command: &mut Command) -> io::Result<(Child, Self)> {
        configure_process_group(command);
        if !super::super::wait::discards_status()? {
            let child = command.spawn()?;
            let tree = Self::attach(&child);
            return Ok((child, tree));
        }

        // An auto-reaped command cannot pin its group through cleanup.
        // Keep a separate leader blocked on a private pipe instead. It has
        // no access to the command's stdin or output pipes.
        let leader = Leader::spawn()?;
        let group = leader.0.id() as i32;
        let child = command.process_group(group).spawn();
        // A caller can reuse the Command after this group is gone.
        configure_process_group(command);
        let child = child?;
        let mut tree = Self::attach(&leader.0);
        tree.leader = Some(leader);
        Ok((child, tree))
    }

    pub(crate) fn attach(child: &Child) -> Self {
        let group = child.id() as i32;
        Self {
            registration: signals::register_process_group(group),
            leader: None,
            group,
        }
    }

    pub(super) fn terminate_group(&self) -> io::Result<()> {
        use nix::sys::signal::{killpg, Signal};
        use nix::unistd::Pid;

        let send = || {
            if !super::super::wait::owns_leader(self.group) {
                return Ok(());
            }
            super::classify_killpg_result(killpg(Pid::from_raw(self.group), Signal::SIGKILL))
        };
        match &self.registration {
            Some(registration) => registration.finish(send).unwrap_or(Ok(())),
            None => send(),
        }
    }
}

pub(super) struct Leader(Child);

impl Leader {
    fn spawn() -> io::Result<Self> {
        let mut leader = Command::new("/bin/cat");
        leader
            .env_clear()
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // Keep the reservation through forwarded interrupts. The private pipe
        // closes on parent exit, even when no destructor runs.
        // SAFETY: signal is async-signal-safe and changes only the helper.
        unsafe {
            leader.pre_exec(|| {
                libc::signal(libc::SIGINT, libc::SIG_IGN);
                libc::signal(libc::SIGTERM, libc::SIG_IGN);
                Ok(())
            });
        }
        leader.spawn().map(Self)
    }
}

impl Drop for Leader {
    fn drop(&mut self) {
        // EOF releases the helper even if spawning the command failed.
        // Darwin may not wake a blocking wait while another child lives.
        drop(self.0.stdin.take());
        if super::super::wait::discards_status().unwrap_or(false) {
            let _ = self.0.try_wait();
        } else {
            let _ = self.0.wait();
        }
    }
}
