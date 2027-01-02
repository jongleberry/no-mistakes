namespace Shop;

public class Field
{
    private readonly Jar j = new();

    public string Read() => j.Message;
}
