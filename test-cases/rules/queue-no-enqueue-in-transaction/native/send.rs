fn publish(topic: &str) {
    crate::db::within(|| {
        let _ = ::rdkafka::ClientConfig::new()
            .set("bootstrap.servers", "east:9092")
            .create::<::rdkafka::producer::FutureProducer>().unwrap()
            .send_result(::rdkafka::producer::FutureRecord::to("tiles").key("a").payload("b"));
        let _ = ::rdkafka::ClientConfig::new()
            .set("bootstrap.servers", "east:9092")
            .create::<::rdkafka::producer::FutureProducer>().unwrap()
            .send_result(::rdkafka::producer::FutureRecord::to(topic).key("a").payload("b"));
        fake.send_result(::rdkafka::producer::FutureRecord::to("tiles"));
    });
}

fn rejected(brokers: &str) {
    crate::db::within(callback);
    crate::db::within(|| {
        wrapper("tiles");
        let _ = ::rdkafka::ClientConfig::new()
            .set("bootstrap.servers", brokers)
            .create::<::rdkafka::producer::FutureProducer>().unwrap()
            .send_result(::rdkafka::producer::FutureRecord::to("tiles"));
        let _ = ::rdkafka::ClientConfig::new()
            .set("bootstrap.servers", "west:9092")
            .create::<::rdkafka::producer::FutureProducer>().unwrap()
            .send_result(fake::FutureRecord::to("tiles"));
        fake::ClientConfig::new().set("bootstrap.servers", "east:9092")
            .create::<::rdkafka::producer::FutureProducer>().unwrap()
            .send_result(record);
        fake::ClientConfig::new().create::<Fake>().unwrap().send_result(record);
        let _later = || ::rdkafka::ClientConfig::new()
            .set("bootstrap.servers", "west:9092")
            .create::<::rdkafka::producer::FutureProducer>().unwrap()
            .send_result(::rdkafka::producer::FutureRecord::to("tiles"));
    });
}
