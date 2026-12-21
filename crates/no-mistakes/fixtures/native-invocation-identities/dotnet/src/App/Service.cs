using System;
using System.Diagnostics;
using Demo.Safe;
using static Demo.Safe.Runner;
using SafeClient = Demo.Safe.Client;
using RiskyClient = Demo.Risky.Client;
using RiskyRunner = Demo.Risky.Runner;

namespace Demo.App
{
public class Service
{
    private readonly Client _fieldClient = new Client();
    public Client PropClient { get; } = new Client();

    public void OwnHelper() {}

    public void ScopedAndStaticCalls(Client[] items)
    {
        OwnHelper();
        this.OwnHelper();
        Run();
        _fieldClient.Send();
        PropClient.Send();
        new Client().Send();
        var sb = new System.Text.StringBuilder();
        foreach (Client item in items)
        {
            item.Send();
        }
        Action<int> cb = x => OwnHelper();
    }

    public void SameNameAndAliases()
    {
        Demo.Safe.Runner.Run();
        RiskyRunner.Run();
        System.Diagnostics.Process.Start("echo");
    }

    public void RepeatedCalls()
    {
        RiskyRunner.Run(); RiskyRunner.Run();
    }

    public void ReceiverSafe()
    {
        var client = new SafeClient();
        client.Send();
    }

    public void ReceiverRisky()
    {
        var client = new RiskyClient();
        client.Send();
    }

    public void ShadowedCall(Action RiskyRunner)
    {
        RiskyRunner();
        void LocalHelper() {}
        LocalHelper();
    }

    public void NonCallReferences()
    {
        var client = new RiskyClient();
        Action m = client.Send;
        Action r = RiskyRunner.Run;
    }

    public void OwnGeneric<T>() {}

    public void GenericCalls()
    {
        OwnGeneric<int>();
        Run<int>();
        RiskyRunner.Run<string>();
        var client = new SafeClient();
        client.Send<int>();
    }
}
}
