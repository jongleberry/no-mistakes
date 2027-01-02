using System.IO;
using Microsoft.VisualStudio.TestTools.UnitTesting;

[TestClass]
public class OptionalTests
{
    [TestMethod]
    [DataRow(false, "Views", DisplayName = "Other.xaml")]
    public void Check(bool enabled, string folder, string page = "Default.xaml") =>
        File.ReadAllText(Path.Combine(folder, page));
}
