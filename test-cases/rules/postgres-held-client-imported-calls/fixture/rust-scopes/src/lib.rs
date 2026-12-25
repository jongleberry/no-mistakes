use sqlx::PgPool;
use tokio::sync::Semaphore;

type Db = sqlx::PgPool;

struct Worker;

impl Worker {
    async fn twice(pool: &PgPool) -> Result<(), sqlx::Error> {
        let _first = pool.acquire().await?;
        let _second = pool.acquire().await?;
        Ok(())
    }

    async fn distinct(first: &PgPool, second: &PgPool) -> Result<(), sqlx::Error> {
        let _first = first.acquire().await?;
        let _second = second.acquire().await?;
        Ok(())
    }
}

mod nested {
    use sqlx::PgPool;

    pub async fn twice(pool: &PgPool) -> Result<(), sqlx::Error> {
        let _first = pool.acquire().await?;
        let _second = pool.acquire().await?;
        Ok(())
    }

    pub async fn distinct(first: &PgPool, second: &PgPool) -> Result<(), sqlx::Error> {
        let _first = first.acquire().await?;
        let _second = second.acquire().await?;
        Ok(())
    }
}

struct Service {
    pool: shared::Database,
}

impl Service {
    fn pool(&self) -> &shared::Database {
        &self.pool
    }
}

async fn unknown_field(service: &Service) {
    service.pool.acquire().await;
    service.pool.acquire().await;
}

async fn unknown_method(service: &Service) {
    service.pool().acquire().await;
    service.pool().acquire().await;
}

struct Gates {
    permits: tokio::sync::Semaphore,
}

impl Gates {
    fn permits(&self) -> &tokio::sync::Semaphore {
        &self.permits
    }
}

async fn clean_field(gates: &Gates) {
    gates.permits.acquire().await;
    gates.permits.acquire().await;
}

async fn clean_method(gates: &Gates) {
    gates.permits().acquire().await;
    gates.permits().acquire().await;
}

use shared::Database;
fn open() -> Database { todo!() }

async fn unknown_constructor() {
    open().acquire().await;
    open().acquire().await;
}

async fn clean_constructor() {
    tokio::sync::Semaphore::new(1).acquire().await;
    tokio::sync::Semaphore::new(1).acquire().await;
}

impl Worker {
    async fn clean(_pool: &PgPool) {}

    async fn clean_sibling_calls(pool: &PgPool) {
        let _first = pool.acquire().await;
        Self::clean(pool).await;
        Worker::clean(pool).await;
    }
}

impl Worker {
    async fn acquires(pool: &PgPool) {
        pool.acquire().await;
    }

    async fn acquiring_sibling_calls(pool: &PgPool) {
        let _first = pool.acquire().await;
        Self::acquires(pool).await;
        Worker::acquires(pool).await;
    }
}

mod inherited_pool {
    use super::*;

    pub async fn twice(pool: &PgPool) -> Result<(), sqlx::Error> {
        let _first = pool.acquire().await?;
        let _second = pool.acquire().await?;
        Ok(())
    }

    pub async fn distinct(first: &PgPool, second: &PgPool) -> Result<(), sqlx::Error> {
        let _first = first.acquire().await?;
        let _second = second.acquire().await?;
        Ok(())
    }
}

mod inherited_alias {
    use super::*;

    pub async fn twice(pool: &Db) -> Result<(), sqlx::Error> {
        let _first = pool.acquire().await?;
        let _second = pool.acquire().await?;
        Ok(())
    }

    pub async fn distinct(first: &Db, second: &Db) -> Result<(), sqlx::Error> {
        let _first = first.acquire().await?;
        let _second = second.acquire().await?;
        Ok(())
    }
}

mod inherited_permits {
    use super::*;

    pub async fn clean_constructor() {
        Semaphore::new(1).acquire().await;
        Semaphore::new(1).acquire().await;
    }

    pub async fn unknown_constructor() {
        open().acquire().await;
        open().acquire().await;
    }
}

mod explicit_parent_import {
    use super::PgPool;

    pub async fn uncertain(pool: &PgPool) {
        pool.acquire().await;
        pool.acquire().await;
    }
}

impl Gates {
    async fn clean_self_field(&self) {
        self.permits.acquire().await;
        self.permits.acquire().await;
    }

    async fn clean_self_method(&self) {
        self.permits().acquire().await;
        self.permits().acquire().await;
    }

    async fn clean_self_field_clone(&self) {
        self.permits.clone().acquire().await;
        self.permits.clone().acquire().await;
    }

    async fn clean_self_method_clone(&self) {
        self.permits().clone().acquire().await;
        self.permits().clone().acquire().await;
    }
}

struct UnknownService {
    pool: shared::Database,
}

impl UnknownService {
    fn pool(&self) -> &shared::Database {
        &self.pool
    }

    async fn unknown_self_field(&self) {
        self.pool.acquire().await;
        self.pool.acquire().await;
    }

    async fn unknown_self_method(&self) {
        self.pool().acquire().await;
        self.pool().acquire().await;
    }
}

impl Worker {
    async fn collision_positive(pool: &PgPool) {
        pool.acquire().await;
    }
}

trait CollisionPositive {
    async fn collision_positive(pool: &PgPool);
}

impl CollisionPositive for Worker {
    async fn collision_positive(_pool: &PgPool) {}
}

impl Worker {
    async fn collision_positive_call(pool: &PgPool) {
        let _first = pool.acquire().await;
        Worker::collision_positive(pool).await;
    }

    async fn collision_clean(_pool: &PgPool) {}
}

trait CollisionClean {
    async fn collision_clean(pool: &PgPool);
}

impl CollisionClean for Worker {
    async fn collision_clean(pool: &PgPool) {
        pool.acquire().await;
    }
}

impl Worker {
    async fn collision_clean_call(pool: &PgPool) {
        let _first = pool.acquire().await;
        Worker::collision_clean(pool).await;
    }
}

struct LifetimeWorker<'a> {
    marker: &'a (),
}

impl<'a> LifetimeWorker<'a> {
    async fn acquires(pool: &PgPool) {
        pool.acquire().await;
    }

    async fn acquiring_sibling_calls(pool: &PgPool) {
        let _first = pool.acquire().await;
        Self::acquires(pool).await;
        LifetimeWorker::acquires(pool).await;
    }
}

struct GenericWorker<T> {
    marker: T,
}

impl<T> GenericWorker<T> {
    async fn clean(_pool: &PgPool) {}

    async fn clean_sibling_calls(pool: &PgPool) {
        let _first = pool.acquire().await;
        Self::clean(pool).await;
        GenericWorker::clean(pool).await;
    }
}

struct GenericGates<T> {
    permits: tokio::sync::Semaphore,
    marker: T,
}

impl<T> GenericGates<T> {
    fn permits(&self) -> &tokio::sync::Semaphore {
        &self.permits
    }

    async fn clean_generic_self_method(&self) {
        self.permits().acquire().await;
        self.permits().acquire().await;
    }
}

async fn clean_generic_argument(gates: &GenericGates<()>) {
    gates.permits().acquire().await;
    gates.permits().acquire().await;
}

use sqlx::PgPool as DatabasePool;

mod inherited_renamed_import {
    use super::*;

    pub async fn twice(pool: &DatabasePool) -> Result<(), sqlx::Error> {
        let _first = pool.acquire().await?;
        let _second = pool.acquire().await?;
        Ok(())
    }

    pub async fn distinct(first: &DatabasePool, second: &DatabasePool) -> Result<(), sqlx::Error> {
        let _first = first.acquire().await?;
        let _second = second.acquire().await?;
        Ok(())
    }
}

mod shadowed_alias {
    use super::*;

    type Db = Database;

    pub async fn uncertain(pool: &Db) {
        let _first = pool.acquire().await;
        pool.acquire().await;
    }
}

mod shadowed_alias_clean {
    use super::*;

    type Db = tokio::sync::Semaphore;

    pub async fn clean(permits: &Db) {
        let _permit = permits.acquire().await;
        permits.acquire().await;
    }
}

mod shadowed_import {
    use super::*;
    use crate::mongo::Db;

    pub async fn uncertain(pool: &Db) {
        let _first = pool.acquire().await;
        pool.acquire().await;
    }
}

mod shadowed_import_clean {
    use super::*;
    use tokio::sync::Semaphore as Db;

    pub async fn clean(permits: &Db) {
        let _permit = permits.acquire().await;
        permits.acquire().await;
    }
}

mod shadowed_struct {
    use super::*;

    struct Gates {
        permits: PgPool,
    }

    impl Gates {
        async fn uncertain(&self) {
            self.permits.acquire().await;
            self.permits.acquire().await;
        }
    }
}

mod shadowed_struct_clean {
    use super::*;

    struct Gates {
        permits: tokio::sync::Semaphore,
    }

    impl Gates {
        async fn clean(&self) {
            let _permit = self.permits.acquire().await;
            self.permits.acquire().await;
        }
    }
}

mod explicit_parent_alias {
    use super::*;
    use super::Db;

    pub async fn twice(pool: &Db) {
        let _first = pool.acquire().await;
        let _second = pool.acquire().await;
    }
}

mod explicit_parent_semaphore {
    use super::*;
    use super::Semaphore;

    pub async fn clean() {
        Semaphore::new(1).acquire().await;
        Semaphore::new(1).acquire().await;
    }
}

mod explicit_parent_struct {
    use super::*;
    use super::Gates;

    pub async fn clean(gates: &Gates) {
        let _permit = gates.permits.acquire().await;
        gates.permits.acquire().await;
    }
}
