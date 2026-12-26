using Parcel;
using static Parcel.Tools;

namespace Outbox;

public class Job : Route
{
    private readonly Mailer client = new(1);
    public Mailer Property { get; } = new("inbox");

    public override void Send(string address) {}

    public void Run(Mailer mailer, Queue queue, string address, int id)
    {
        mailer.Send("a");
        mailer.Send(1);
        queue.Send("a");
        Mailer local = new(address);
        local.Send(id);
        client.Send(address);
        this.client.Send(2);
        Property.Send("b");
        base.Send("c");
        Tools.Dispatch(3);
        Dispatch("d");
        var other = new Mailer(4);
        other.Send("e");
        Tools.Dispatch(true);
        Tools.Dispatch('f');
        Tools.Dispatch(id: 7);
        Tools.Dispatch(1 + 2);
    }

    public Mailer Create() => new(5);

    public Mailer Replace(Mailer previous)
    {
        previous = new("replacement");
        previous.Send(9);
        return new(6);
    }

    public void Indirect(IRoute route, Route parent, dynamic value, System.Action<string> callback)
    {
        route.Send("a");
        parent.Send("b");
        this.Send("c");
        value.Send("d");
        callback("e");
        Tools.Dispatch(value);
        Tools.Dispatch(null);
        Selector.Choose<string>(1);
    }
}

public static class Selector
{
    public static void Choose<T>(int value) where T : struct {}
    public static void Choose<T>(long value) where T : class {}
}
