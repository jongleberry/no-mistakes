namespace Shop;

public static class Maker
{
    public static Vessel Create() => new Vessel();
}

public static class GenericMaker<T>
{
    public static Vessel Create() => new Vessel();
}
