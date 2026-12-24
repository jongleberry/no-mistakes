using System.Threading.Tasks;
using Confluent.Kafka;

class SplitArgument
{
    private readonly IProducer<string, string> producer;

    public SplitArgument(IProducer<string, string> producer) => this.producer = producer;

    public Task Send(Message<string, string> message)
    {
        return Confirm(
#if NET8_0_OR_GREATER
            producer.ProduceAsync("invoices.sent", message)
#else
            producer.ProduceAsync("invoices.sent.legacy", message)
#endif
        );
    }

#if NET8_0_OR_GREATER
    public Task Refund(Message<string, string> message) =>
        producer.ProduceAsync("invoices.refunded", message);
#else
    public Task Refund(Message<string, string> message) =>
        producer.ProduceAsync("invoices.refunded.legacy", message);
#endif

    private static Task Confirm(Task delivery) => delivery;
}
