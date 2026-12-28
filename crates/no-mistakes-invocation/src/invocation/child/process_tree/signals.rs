use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, Weak};

pub(crate) struct SignalRegistry {
    groups: Mutex<BTreeMap<i32, Arc<()>>>,
}

impl SignalRegistry {
    pub(crate) fn new() -> Self {
        Self {
            groups: Mutex::new(BTreeMap::new()),
        }
    }

    pub(crate) fn register(self: &Arc<Self>, process_group: i32) -> GroupRegistration {
        let token = Arc::new(());
        self.groups
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(process_group, Arc::clone(&token));
        GroupRegistration {
            registry: Arc::clone(self),
            process_group,
            token,
        }
    }

    // Unregistering must wait for in-flight sends before the caller reaps
    // the leader. A snapshot would let a group number escape that lifetime.
    pub(crate) fn for_each_group(&self, mut send: impl FnMut(i32)) {
        let groups = self
            .groups
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for &group in groups.keys() {
            send(group);
        }
    }
}

pub(crate) struct GroupRegistration {
    registry: Arc<SignalRegistry>,
    process_group: i32,
    token: Arc<()>,
}

impl GroupRegistration {
    // SIGKILL can release an auto-reaped leader immediately. Only one of
    // direct cleanup and the deadline sweep can claim a registration. A
    // late drop must not remove a newer registration for the same number.
    // Hold the lock through delivery so the watchdog cannot exit the
    // parent between removing the registration and killing its group.
    pub(super) fn finish<T>(&self, send: impl FnOnce() -> T) -> Option<T> {
        let mut groups = self
            .registry
            .groups
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if groups
            .get(&self.process_group)
            .is_some_and(|token| Arc::ptr_eq(token, &self.token))
        {
            groups.remove(&self.process_group);
            return Some(send());
        }
        None
    }
}

impl Drop for GroupRegistration {
    fn drop(&mut self) {
        self.finish(|| ());
    }
}

fn active_registry() -> &'static Mutex<Option<Weak<SignalRegistry>>> {
    static ACTIVE: OnceLock<Mutex<Option<Weak<SignalRegistry>>>> = OnceLock::new();
    ACTIVE.get_or_init(|| Mutex::new(None))
}

pub(crate) struct ParentSignalForwardingGuard {
    registry: Option<Arc<SignalRegistry>>,
    signal_handle: Option<signal_hook::iterator::Handle>,
    signal_thread: Option<std::thread::JoinHandle<()>>,
}

impl ParentSignalForwardingGuard {
    pub(crate) fn install(enabled: bool) -> std::io::Result<Self> {
        if !enabled {
            return Ok(Self {
                registry: None,
                signal_handle: None,
                signal_thread: None,
            });
        }
        let signals = signal_hook::iterator::Signals::new([
            signal_hook::consts::SIGINT,
            signal_hook::consts::SIGTERM,
        ])?;
        let signal_handle = signals.handle();
        let registry = Arc::new(SignalRegistry::new());
        *active_registry()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::downgrade(&registry));
        let listener_registry = Arc::clone(&registry);
        let observer = crate::hooks::current_observer();
        let signal_thread = spawn_signal_listener(signals, listener_registry, move |signal| {
            if let Some(observer) = observer {
                observer.render_progress_signal_stderr();
            }
            signal_hook::low_level::emulate_default_handler(signal)
        });
        Ok(Self {
            registry: Some(registry),
            signal_handle: Some(signal_handle),
            signal_thread: Some(signal_thread),
        })
    }
}

pub(super) fn terminate_registered_groups() {
    let registry = active_registry()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .and_then(Weak::upgrade);
    if let Some(registry) = registry {
        let mut groups = registry
            .groups
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for group in std::mem::take(&mut *groups).into_keys() {
            forward_signal(group, nix::libc::SIGKILL);
        }
    }
}

pub(crate) fn register_process_group(process_group: i32) -> Option<GroupRegistration> {
    active_registry()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .and_then(Weak::upgrade)
        .map(|registry| registry.register(process_group))
}

pub(crate) fn forward_signal(process_group: i32, signal: i32) {
    if !super::super::wait::owns_leader(process_group) {
        return;
    }
    // SAFETY: kill takes only integer process-group and signal values and borrows no Rust memory.
    unsafe {
        nix::libc::kill(-process_group, signal);
    }
}

pub(crate) fn spawn_signal_listener<R>(
    mut signals: signal_hook::iterator::Signals,
    registry: Arc<SignalRegistry>,
    terminate_parent: impl FnOnce(i32) -> R + Send + 'static,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        if let Some(signal) = signals.forever().next() {
            registry.for_each_group(|group| forward_signal(group, signal));
            let _ = terminate_parent(signal);
        }
    })
}

impl Drop for ParentSignalForwardingGuard {
    fn drop(&mut self) {
        if let Some(registry) = self.registry.take() {
            let mut active = active_registry()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if active
                .as_ref()
                .and_then(Weak::upgrade)
                .is_some_and(|active| Arc::ptr_eq(&active, &registry))
            {
                *active = None;
            }
        }
        if let Some(handle) = self.signal_handle.take() {
            handle.close();
        }
        if let Some(thread) = self.signal_thread.take() {
            let _ = thread.join();
        }
    }
}
