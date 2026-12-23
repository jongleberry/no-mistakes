namespace DotnetProxy;

public static class Broken
{
    public static int Add(int a, int b) => a ++++++ b
    public static string x = "unterminated
}
