namespace Shop;

public static class Maker
{
    public static T Echo<T>(T input) => input;
    public static Cup Replace(Bowl input) => new Cup();
    public static Shop.Bowl Create() => new Bowl();
    public static Bowl? TryCreate() => new Bowl();
}
