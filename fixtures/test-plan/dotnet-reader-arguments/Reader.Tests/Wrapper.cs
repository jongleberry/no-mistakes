static class Wrapper
{
    public static string ReadPage(string page) =>
        Reader.Read(label: "unused", path: Paths.Locate(page));
}
