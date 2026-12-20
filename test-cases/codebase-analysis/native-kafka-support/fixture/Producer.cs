using Confluent.Kafka;
class Sender {
    Task Publish(IProducer<string, string> producer, Message<string, string> message) =>
        producer.ProduceAsync("shape.created", message);
}
