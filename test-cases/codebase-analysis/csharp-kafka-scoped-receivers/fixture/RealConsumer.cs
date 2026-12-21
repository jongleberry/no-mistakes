using Confluent.Kafka;

class RealConsumer
{
    private readonly IConsumer<string, string> consumer;

    void ConsumeWithShadow(IMessageBus consumer)
    {
        consumer.Subscribe("orders.shadowed_bus");
        this.consumer.Subscribe("orders.confirmed");
    }

    void ConsumeReal(IConsumer<string, string> client)
    {
        client.Subscribe("orders.shipped");
    }
}
