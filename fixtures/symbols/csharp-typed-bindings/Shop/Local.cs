namespace Shop;

public class Local
{
    public string Read()
    {
        Jar j = new();
        return j.Message;
    }
}
