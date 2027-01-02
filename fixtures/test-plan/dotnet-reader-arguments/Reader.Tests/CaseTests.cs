using System.IO;
using NUnit.Framework;

public class CaseTests
{
    [TestCase(true, "Views", "Params.xaml", TestName = "Other.xaml")]
    public void Check(bool enabled, params string[] parts) => File.ReadAllText(Path.Combine(parts));
}
