import Kafka
func publish(_ producer: KafkaProducer) throws {
    try producer.send(KafkaProducerMessage(topic: "shape.created", value: "circle"))
}
