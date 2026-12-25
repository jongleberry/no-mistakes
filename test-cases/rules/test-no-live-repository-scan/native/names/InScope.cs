using System.IO;

public class MemberTests
{
    private readonly FakeDirectory Directory = new();

    public void Field() { Directory.GetFiles(Environment.CurrentDirectory); }
}

public class PropertyTests
{
    public void Property() { Directory.GetFiles(Environment.CurrentDirectory); }

    private FakeDirectory Directory { get; } = new();
}

public record RecordCase(FakeDirectory Directory)
{
    public void Scans() { Directory.GetFiles(Environment.CurrentDirectory); }
}

public class ValueTests
{
    public void Parameter(FakeDirectory Directory)
    {
        Directory.GetFiles(Environment.CurrentDirectory);
    }

    public void Local()
    {
        var Directory = new FakeDirectory();
        Directory.GetFiles(Environment.CurrentDirectory);
    }

    public void OutOfScope()
    {
        Directory.GetFiles(Environment.CurrentDirectory);
    }
}

public class TypePositionTests
{
    private string DirectoryInfo { get; set; }

    public void Scans() { new DirectoryInfo(Environment.CurrentDirectory).GetFiles(); }
}
