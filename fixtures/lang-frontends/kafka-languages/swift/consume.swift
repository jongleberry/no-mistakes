import Kafka

func listen(_ consumer: KafkaConsumer, bus: EventBus, env: String) async throws {
    try await consumer.subscribe(topics: ["mail.welcome", "^mail.*", "mail.\(env)"])
    try await bus.subscribe(topics: ["mail.unrelated"])
}
