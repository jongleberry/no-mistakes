namespace Shop;

public class Foreach
{
    public void Read(Jar[] jars)
    {
        foreach (Jar j in jars)
            _ = j.Message;
    }
}
