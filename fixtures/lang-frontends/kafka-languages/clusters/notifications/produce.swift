import Kafka

func publish(_ producer: KafkaProducer) throws {
    try producer.send(KafkaProducerMessage(topic: "mail.welcome", value: "ok"))
}
