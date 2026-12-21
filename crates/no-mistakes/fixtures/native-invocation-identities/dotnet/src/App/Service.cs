using System;
using System.Diagnostics;
using SafeClient = Demo.Safe.Client;
using RiskyClient = Demo.Risky.Client;
using RiskyRunner = Demo.Risky.Runner;

namespace Demo.App;

public class Service
{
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
}
