namespace Review.Core;

public static class Tools
{
    public static Jar Current { get; } = new();

    public static void Close() { }

    public static class Inner
    {
        public static void Lock() { }
    }
}
