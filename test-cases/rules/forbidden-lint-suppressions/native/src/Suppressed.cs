using System.Diagnostics.CodeAnalysis;

namespace SampleApp;

public class Suppressed
{
    // no-mistakes-disable-next-line forbidden-lint-suppressions -- reviewed exception
#pragma warning disable CA1001
    [SuppressMessage("Design", "CA1001")] // no-mistakes-disable-line forbidden-lint-suppressions -- reviewed exception
    public void Run() {}
}
