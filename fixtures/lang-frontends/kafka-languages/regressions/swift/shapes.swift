import Kafka

struct Shapes {
    let consumer: KafkaConsumer
    let bus: CustomBus

    func run(producer: KafkaProducer, env: String) async throws {
        let msg = Kafka.KafkaProducerMessage<String, String>(topic: #"swift.raw"#, value: "v")
        try producer.send(msg)
        try producer.send(KafkaProducerMessage(topic: "swift.escaped\\name", value: "v"))
        try producer.send(KafkaProducerMessage(topic: "swift.\(env)", value: "v"))
        try producer.send(OtherMessage(topic: "swift.other_msg", value: "v"))

        try await self.consumer.subscribe(topic: "swift.single")
        try await consumer.subscribe(["swift.unlabeled_arr", "^regex.*"])
        try await consumer.subscribe("swift.unlabeled_str")
        try await bus.subscribe(topics: ["swift.bus_ignored"])

        var config = KafkaConsumerConfiguration(
            consumptionStrategy: .group(id: "g", topics: ["swift.group1", "swift.group2"])
        )
        config.consumptionStrategy = .partition(groupID: "g", topic: "swift.partition", partition: 0)
        _ = KafkaConsumerConfiguration.ConsumptionStrategy.group(id: "g", topics: ["swift.explicit_group"])
        _ = OtherBuilder.group(id: "g", topics: ["swift.unrelated_group"])
    }
}
