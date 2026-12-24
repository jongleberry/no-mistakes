using System.Threading.Tasks;
using Confluent.Kafka;

class SplitBody
{
    private readonly IProducer<string, string> producer;

    public SplitBody(IProducer<string, string> producer) => this.producer = producer;

    public Task Create(Message<string, string> message)
#if NET8_0_OR_GREATER
        => producer.ProduceAsync("orders.created", message);
#else
    {
        return producer.ProduceAsync("orders.created.legacy", message);
    }
#endif

#if NET8_0_OR_GREATER
    public Task Cancel(Message<string, string> message) =>
        producer.ProduceAsync("orders.cancelled", message);
#else
    public Task Cancel(Message<string, string> message) =>
        producer.ProduceAsync("orders.cancelled.legacy", message);
#endif
}
