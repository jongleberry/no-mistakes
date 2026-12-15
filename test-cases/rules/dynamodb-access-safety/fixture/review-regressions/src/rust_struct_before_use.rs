pub struct DeclaredAbove {
    pub ddb: Client,
}

pub struct UnrelatedRepo {
    pub ddb: OtherClient,
}

use aws_sdk_dynamodb::Client;

struct OtherClient;

impl OtherClient {
    async fn scan(&self) -> Self {
        Self
    }
    fn table_name(self, _name: &str) -> Self {
        self
    }
    async fn send(self) -> Result<(), ()> {
        Ok(())
    }
}

impl DeclaredAbove {
    pub async fn run(&self) {
        let _ = self.ddb.scan().table_name("orders").send().await;
    }
}

impl UnrelatedRepo {
    pub async fn run_unrelated(&self, repo: &UnrelatedRepo) {
        let _ = self.ddb.scan().table_name("orders").send().await;
        let _ = repo.ddb.scan().table_name("orders").send().await;
    }
}
