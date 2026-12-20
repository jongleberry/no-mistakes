using Confluent.Kafka;
class Listener {
    void Listen(IConsumer<string, string> consumer) => consumer.Subscribe("shape.created");
}
