using System;
using System.IO;

public class ScanTests
{
    private string MakeOwned()
    {
        var dir = Path.Combine(Path.GetTempPath(), Guid.NewGuid().ToString());
        return dir;
    }

    public void Scans(string unknownRoot)
    {
        Directory.GetFiles(Environment.CurrentDirectory);
        Directory.GetFiles(Path.GetTempPath());
        Directory.GetFiles(Path.Combine(Path.GetTempPath(), Guid.NewGuid().ToString()));
        Directory.GetFiles(MakeOwned());
        Directory.GetFiles("fixtures/sample");
        Directory.GetFiles(Path.Combine("fixtures", "..", "src"));
        Directory.GetFiles(unknownRoot);
    }
}

class Writes {
    void Scan() {
        var root = Directory.CreateTempSubdirectory().FullName;
        root = Environment.CurrentDirectory;
        Directory.GetFiles(root);
        if (root.Length == 0) { root = Directory.CreateTempSubdirectory().FullName; }
        Directory.GetFiles(root);
    }
}

class FixturePaths {
    void Scan(Fixture fixture) {
        Directory.GetFiles(fixture.GetCurrentDirectory());
        Directory.GetFiles(fixture.GetTempPath());
        Directory.GetFiles(fixture.CreateTempSubdirectory().FullName);
        Directory.GetFiles(global::System.IO.Directory.CreateTempSubdirectory().FullName);
        Directory.GetFiles(System.IO.Directory.GetCurrentDirectory());
        Directory.GetFiles(System.IO.Path.GetTempPath());
    }
}

class DirectoryInfoLocals {
    void Scan(string unknownRoot) {
        var live = new DirectoryInfo(Environment.CurrentDirectory);
        live.GetFiles();
        DirectoryInfo implicitLive = new(AppContext.BaseDirectory);
        implicitLive.EnumerateFiles();
        var unknown = new DirectoryInfo(unknownRoot);
        unknown.EnumerateDirectories();
        var bounded = new DirectoryInfo("fixtures/sample");
        bounded.GetFiles();
        var owned = Directory.CreateTempSubdirectory();
        owned.EnumerateFiles();
        var custom = new CustomDir(Environment.CurrentDirectory);
        custom.GetFiles();
    }
}
