using Confluent.Kafka;

class BillingConsumer
{
    void Listen(IConsumer<string, string> consumer) => consumer.Subscribe("mail.welcome");
}
