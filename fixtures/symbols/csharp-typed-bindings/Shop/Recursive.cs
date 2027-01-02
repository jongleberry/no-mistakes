namespace Shop;

public class Recursive
{
    public string Read(object o) => o is Jar { } j ? j.Message : "";
}
