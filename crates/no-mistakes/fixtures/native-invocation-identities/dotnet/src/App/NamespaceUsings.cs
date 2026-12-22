namespace Demo.NsA
{
    using Target = Demo.Safe.Runner;
    using static Demo.Safe.Runner;

    public class CallerA
    {
        public void Call()
        {
            Target.Run();
            Run();
        }
    }
}

namespace Demo.NsB
{
    using Target = Demo.Risky.Runner;
    using static Demo.Risky.Runner;

    public class CallerB
    {
        public void Call()
        {
            Target.Run();
            Run();
        }
    }
}
