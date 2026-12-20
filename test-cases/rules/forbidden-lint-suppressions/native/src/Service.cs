using System.Diagnostics.CodeAnalysis;
using Other = Custom.Attrs;

[assembly: global::System.Diagnostics.CodeAnalysis.SuppressMessage("Design", "CA1062")]

namespace SampleApp;

public class Service
{
#pragma warning disable CA1001, CS0168
#pragma warning disable CA1822 // trailing comment
#pragma warning disable
#pragma warning restore CA1001

    [SuppressMessage("Design", "CA1001:Types that own disposable fields should be disposable", Justification = "Reviewed")]
    [System.Diagnostics.CodeAnalysis.SuppressMessageAttribute("Performance", "CA1822")]
    [SuppressMessage(checkId: "CA2000", category: "Reliability")]
    [SuppressMessage("Design", @"CA1001")]
    [Other.SuppressMessage("Design", "CA1001")]
    [Custom.SuppressMessage("Design", "CA1001")]
    public void Run()
    {
        var example = "#pragma warning disable CA1001";
        // #pragma warning disable CA1001
        _ = example;
    }
}
