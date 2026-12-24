using Confluent.Kafka;

// Café orders.
class OrderProducer {
    void Send(IProducer<string, string> producer, Message<string, string> message) =>
        producer.ProduceAsync("orders.created", message);
}
