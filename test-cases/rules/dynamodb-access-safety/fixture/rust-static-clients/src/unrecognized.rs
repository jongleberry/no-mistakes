use aws_sdk_dynamodb::{types::AttributeValue, Client};
use crate::shared::{client as imported_client, IMPORTED};
use std::sync::{Arc, LazyLock, OnceLock};

type Alias = LazyLock<Client>;

static LAZY: LazyLock<Client> = LazyLock::new(build);
static ONCE: OnceLock<Client> = OnceLock::new();
static ALIASED: Alias = LazyLock::new(build);
static SHARED: LazyLock<Arc<Client>> = LazyLock::new(build_arc);
static MAYBE: LazyLock<Option<Client>> = LazyLock::new(|| Some(build()));
static THIRD_PARTY: once_cell::sync::Lazy<Client> = once_cell::sync::Lazy::new(build);
lazy_static::lazy_static! {
    static ref GENERATED: Client = build();
}
thread_local! {
    static PER_THREAD: Client = build();
}

fn optional() -> Option<&'static Client> { ONCE.get() }
fn fallible() -> Result<&'static Client, Error> { Ok(&LAZY) }
fn generic<Client>() -> Client { todo!() }
fn opaque() -> impl Store { todo!() }

#[cfg(test)]
fn either() -> MockClient { todo!() }
#[cfg(not(test))]
fn either() -> &'static Client { &LAZY }

struct Repository;
impl Repository {
    fn associated() -> &'static Client { &LAZY }
    fn method(&self) -> &'static Client { &LAZY }
}

pub async fn declarations(repository: Repository) {
    let _ = ALIASED.scan().table_name("t").send().await; // unresolved
    let _ = SHARED.scan().table_name("t").send().await; // unresolved
    let _ = MAYBE.as_ref().unwrap().scan().table_name("t").send().await; // unresolved
    let _ = THIRD_PARTY.scan().table_name("t").send().await; // unresolved
    let _ = GENERATED.scan().table_name("t").send().await; // unresolved
    let _ = PER_THREAD.scan().table_name("t").send().await; // unresolved
    let _ = IMPORTED.scan().table_name("t").send().await; // unresolved
    let _ = crate::unrecognized::LAZY.scan().table_name("t").send().await; // unresolved
    let _ = crate::shared::client().scan().table_name("t").send().await; // unresolved
    let _ = imported_client().scan().table_name("t").send().await; // unresolved
    let _ = optional().unwrap().scan().table_name("t").send().await; // unresolved
    let _ = fallible()?.scan().table_name("t").send().await; // unresolved
    let _ = generic().scan().table_name("t").send().await; // unresolved
    let _ = opaque().scan().table_name("t").send().await; // unresolved
    let _ = either().scan().table_name("t").send().await; // unresolved
    let _ = Repository::associated().scan().table_name("t").send().await; // unresolved
    let _ = repository.method().scan().table_name("t").send().await; // unresolved
    let _ = super::LAZY.scan().table_name("t").send().await; // unresolved
}

pub async fn accessors_of_once() -> Option<()> {
    let _ = ONCE.get()?.scan().table_name("t").send().await; // unresolved
    let _ = ONCE.get().cloned().unwrap().scan().table_name("t").send().await; // unresolved
    let _ = ONCE.get().map(identity).unwrap().scan().table_name("t").send().await; // unresolved
    let _ = ONCE.get_or_try_init(try_build)?.scan().table_name("t").send().await; // unresolved
    let _ = LazyLock::force(&LAZY).scan().table_name("t").send().await; // unresolved
    let _ = LAZY.as_ref().scan().table_name("t").send().await; // unresolved
    let _ = ONCE.unwrap().scan().table_name("t").send().await; // unresolved
    None
}

pub async fn other_bindings() {
    let Some(early) = ONCE.get() else { return };
    let _ = early.scan().table_name("t").send().await; // unresolved
    match ONCE.get() {
        Some(matched) => {
            let _ = matched.scan().table_name("t").send().await; // unresolved
        }
        None => {}
    }
    while let Some(looped) = ONCE.get() {
        let _ = looped.scan().table_name("t").send().await; // unresolved
    }
    if let Ok(wrong) = ONCE.get() {
        let _ = wrong.scan().table_name("t").send().await; // unresolved
    }
}

static PRIMARY: LazyLock<Client> = LazyLock::new(build);
static BOTH: [LazyLock<Client>; 2] = [LazyLock::new(build), LazyLock::new(build)];

pub async fn expressions(flag: bool) {
    let _ = (if flag { &*PRIMARY } else { &*LAZY }).scan().table_name("t").send().await; // unresolved
    let _ = { &*PRIMARY }.scan().table_name("t").send().await; // unresolved
    let _ = BOTH[0].scan().table_name("t").send().await; // unresolved
    let _ = Arc::new(PRIMARY.clone()).scan().table_name("t").send().await; // unresolved
    if let Some(chained) = ONCE.get() && flag {
        let _ = chained.scan().table_name("t").send().await; // unresolved
    }
}

mod renamed_client {
    use std::sync::LazyLock;
    type Db = aws_sdk_dynamodb::Client;
    static STORE: LazyLock<Db> = LazyLock::new(build);

    pub async fn read() {
        let _ = STORE.scan().table_name("t").send().await; // unresolved
    }
}

mod two_candidates {
    use std::sync::LazyLock;
    #[cfg(test)]
    use crate::mock::Client;
    #[cfg(not(test))]
    use aws_sdk_dynamodb::Client;

    static STORE: LazyLock<Client> = LazyLock::new(build);

    pub async fn read() {
        let _ = STORE.scan().table_name("t").send().await; // unresolved
    }
}
