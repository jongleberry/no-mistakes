namespace Shop;

public class Pattern
{
    public string Read(object o) => o is Jar j ? j.Message : "";
}
