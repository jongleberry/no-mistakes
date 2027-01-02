using Review.Core;

namespace Review.Use;

public class UnreadableNameFallback
{
    private Jar jar = new();

    public void Run()
    {
        var jar = GetUnknown();
        jar.Seal();
    }

    public void RunWrapper()
    {
        GetWrapper().Jar.Seal();
    }

    private dynamic GetUnknown() => null;

    private Wrapper GetWrapper() => new();
}

public class Wrapper
{
    public dynamic Jar { get; } = null;
}
