using Confluent.Kafka;

// Café orders.
class OrderConsumer {
    void Listen(IConsumer<string, string> consumer) => consumer.Subscribe("orders.created");
}
