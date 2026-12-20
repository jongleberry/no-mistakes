using Custom.Messaging;

class Unrelated
{
    void Run(IBus bus, object msg)
    {
        bus.ProduceAsync("not.kafka", msg);
        bus.Subscribe("not.kafka");
        bus.Subscribe(["not.kafka.arr"]);
    }
}
