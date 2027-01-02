namespace Shop;

public class Deconstruction
{
    public string Read((Jar, int) item)
    {
        (Jar j, int count) = item;
        return j.Message;
    }
}
