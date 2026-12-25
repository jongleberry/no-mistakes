public class ImplicitUsingsTests
{
    public void Scans()
    {
        Directory.GetFiles(Directory.GetCurrentDirectory());
        new DirectoryInfo(Environment.CurrentDirectory).GetFiles();
        Directory.GetFiles("fixtures/sample");
        Directory.GetFiles(Path.Combine(Path.GetTempPath(), Guid.NewGuid().ToString()));
    }
}
