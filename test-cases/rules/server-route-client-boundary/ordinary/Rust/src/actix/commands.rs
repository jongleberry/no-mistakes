use reqwest::Client;
use actix_web::web::Query;
struct Commands { queue: Queue }
impl Commands {
    fn dispatch(&self, Query(params): Query<Params>, id: u64) {
        self.queue.get(id).send();
        params.get(id).send();
        let queue = Queue::new();
        queue.get(id).send();
        Queue::new().get(id).send();
        get(list).post(create).send();
    }
}
