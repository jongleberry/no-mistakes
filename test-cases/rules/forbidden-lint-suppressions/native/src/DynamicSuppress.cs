using System.Diagnostics.CodeAnalysis;

namespace SampleApp;

public class DynamicSuppress
{
    private const string RuleId = "CA1001";

    [SuppressMessage("Design", RuleId)]
    public void First() {}

    [SuppressMessage("Design", $"CA{1001}")]
    public void Second() {}
}
