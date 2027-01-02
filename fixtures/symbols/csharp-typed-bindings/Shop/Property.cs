namespace Shop;

public class Property
{
    public Jar Item { get; } = new();

    public string Read() => Item.Message;
}
