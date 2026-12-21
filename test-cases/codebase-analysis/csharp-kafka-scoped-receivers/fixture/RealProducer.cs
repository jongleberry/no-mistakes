using Confluent.Kafka;

class RealProducer
{
    private readonly IProducer<string, string> producer;

    void PublishWithShadow(IMessageBus producer, Message<string, string> message)
    {
        producer.ProduceAsync("orders.shadowed_bus", message);
        this.producer.ProduceAsync("orders.confirmed", message);
    }

    void PublishReal(IProducer<string, string> client, Message<string, string> message)
    {
        client.ProduceAsync("orders.shipped", message);
    }
}
