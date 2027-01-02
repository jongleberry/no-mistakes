namespace Shop;

public static class ClassCall
{
    public static void Label(this Labelled jar) {}
    public static void Use(Labelled jar) => jar.Label();
}
