using System.IO;

static class Paths
{
    public static string Locate(string file, string dir = "Views") =>
        Path.Combine(path2: file, path1: dir);
}
