import Kafka
func listen(_ consumer: KafkaConsumer) async throws {
    try await consumer.subscribe(topics: ["shape.created"])
}
