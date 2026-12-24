using Confluent.Kafka;

class Consumer
{
    public void Listen(IConsumer<string, string> consumer)
    {
        consumer.Subscribe(new[]
        {
            "orders.created",
            "orders.created.legacy",
            "orders.cancelled",
            "orders.cancelled.legacy",
            "invoices.sent",
            "invoices.sent.legacy",
            "invoices.refunded",
            "invoices.refunded.legacy",
        });
    }
}
