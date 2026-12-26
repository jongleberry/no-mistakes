using System.Diagnostics;
using Xunit;

namespace Greet.E2E;

public class RunTests
{
    [Fact]
    public void Run()
    {
        var start = new ProcessStartInfo("dotnet", "run --project src/Greet") { RedirectStandardOutput = true };
        using var process = Process.Start(start)!;
        Assert.Equal("hello\n", process.StandardOutput.ReadToEnd());
    }
}
