using System;
using SafeClient = Demo.Safe.Client;

namespace Demo.App
{
    public class OverloadedApi
    {
        public OverloadedApi(int x) { Demo.Safe.Runner.Run(); }
        public OverloadedApi(string s) { Demo.Risky.Runner.Run(); }
        public static void Run(int x) { Demo.Safe.Runner.Run(); }
        public static void Run(string s) { Demo.Risky.Runner.Run(); }
    }

    public class Holder
    {
        public Holder Nested { get; } = new Holder();
        public Holder Inner { get; } = new Holder();
        public void Format() {}
    }

    public class ReviewFindings
    {
        public Holder Nested { get; } = new Holder();

        public Action? GetHandler() => null;

        public void ConditionalAndUnrecognizedCalls(SafeClient? service, Action? handler)
        {
            service?.Send();
            handler?.Invoke();
            (GetHandler())();
        }

        public void LocalMemberChains(Holder customer, Holder Demo)
        {
            customer.Inner.Format();
            Demo.Safe.Runner.Run();
            this.Nested.Inner.Format();
        }

        public void CallsOverloaded()
        {
            OverloadedApi.Run(1);
            var o = new OverloadedApi(1);
        }
    }
}
