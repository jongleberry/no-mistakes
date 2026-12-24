using Directory = Acme.Files.FakeDirectory;
using DirectoryInfo = System.IO.DirectoryInfo;

public class AliasTests
{
    public void Scans()
    {
        Directory.GetFiles(Environment.CurrentDirectory);
        new DirectoryInfo(Environment.CurrentDirectory).GetFiles();
    }
}
