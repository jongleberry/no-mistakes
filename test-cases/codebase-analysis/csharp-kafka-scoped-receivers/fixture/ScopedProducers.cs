using Confluent.Kafka;

class ScopedProducers
{
    void PublishKafka(IProducer<string, string> producer, Message<string, string> message)
    {
        producer.ProduceAsync("orders.created", message);
    }

    void PublishBus(IMessageBus producer, Message<string, string> message)
    {
        producer.ProduceAsync("orders.bus_only", message);
        producer.Produce("orders.bus_sync", message);
    }
}
