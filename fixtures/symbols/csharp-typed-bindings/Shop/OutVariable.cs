namespace Shop;

public class OutVariable
{
    public string Read(System.Collections.Generic.Queue<Jar> jars)
    {
        return jars.TryDequeue(out Jar j) ? j.Message : "";
    }
}
