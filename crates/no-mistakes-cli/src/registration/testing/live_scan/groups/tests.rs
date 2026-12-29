use super::*;
use no_mistakes_core::diagnostics::{current_timing_kind, InvocationObserver};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

#[test]
fn overlaps_two_groups_and_publishes_once_in_input_order() {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    let observer = InvocationObserver::new(true);
    let (send, receive) = mpsc::channel();
    let receive = Mutex::new(receive);
    let result = pool
        .install(|| {
            with_observer(Some(observer.clone()), || {
                scan(&[0, 1, 2, 3, 4], |&group| {
                    assert!(Arc::ptr_eq(&current().unwrap(), &observer));
                    assert_eq!(current_timing_kind(), TimingKind::Parallel);
                    let thread = std::thread::current().id();
                    match group {
                        0 => {
                            let other = receive
                                .lock()
                                .unwrap()
                                .recv_timeout(Duration::from_secs(10))
                                .unwrap();
                            assert_ne!(thread, other);
                        }
                        1 => send.send(thread).unwrap(),
                        _ => {}
                    }
                    Ok((group, thread))
                })
            })
        })
        .unwrap();
    assert_eq!(
        result.iter().map(|item| item.0).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4]
    );
    assert!(result
        .iter()
        .all(|item| item.1 == result[0].1 || item.1 == result[1].1));
    assert!(pool
        .broadcast(|_| current().is_none())
        .into_iter()
        .all(|clean| clean));
}

#[test]
fn preserves_first_failure_and_keeps_single_worker_serial() {
    for threads in [1, 2] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| {
            let error = scan(&[1, 2], |&group| -> Result<()> {
                anyhow::bail!("group {group}");
            })
            .unwrap_err();
            assert_eq!(error.to_string(), "group 1");
            let thread = std::thread::current().id();
            let actual = scan(&[1], |_| Ok(std::thread::current().id())).unwrap();
            assert_eq!(actual, [thread]);
        });
    }
}

#[test]
fn a_failure_cannot_be_hidden_by_later_successes() {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .unwrap();
    let error = pool
        .install(|| {
            scan(&[0, 1, 2, 3], |&group| {
                anyhow::ensure!(group != 0, "first group");
                Ok(group)
            })
        })
        .unwrap_err();
    assert_eq!(error.to_string(), "first group");
}
