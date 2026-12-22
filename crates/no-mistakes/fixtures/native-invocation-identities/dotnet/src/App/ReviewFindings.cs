using System;
using SafeClient = Demo.Safe.Client;

namespace Demo.App
{
    public class OverloadedApi
    {
        public OverloadedApi(int x)
        {
            void InitLocal() { Demo.Safe.Runner.Run(); }
            InitLocal();
        }
        public OverloadedApi(string s)
        {
            void InitLocal() { Demo.Risky.Runner.Run(); }
            InitLocal();
        }
        public static void Run(int x)
        {
            void Local()
            {
                void Inner() { Demo.Safe.Runner.Run(); }
                Inner();
            }
            Local();
        }
        public static void Run(string s)
        {
            void Local() { Demo.Risky.Runner.Run(); }
            Local();
        }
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
