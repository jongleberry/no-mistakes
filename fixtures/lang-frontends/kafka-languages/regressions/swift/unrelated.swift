import Combine

func run(bus: EventBus) async throws {
    _ = KafkaProducerMessage(topic: "not.kafka", value: "x")
    try await bus.subscribe(topics: ["not.kafka"])
}
