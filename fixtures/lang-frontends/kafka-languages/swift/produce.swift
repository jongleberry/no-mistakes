import Kafka

func publish(_ producer: KafkaProducer, env: String) throws {
    try producer.send(KafkaProducerMessage(topic: "mail.welcome", value: "hi"))
    try producer.send(KafkaProducerMessage(topic: "mail.\(env)", value: "hi"))
    try producer.send(KafkaProducerMessage(topic: env, value: "hi"))
    try producer.send("mail.unrelated")
}
