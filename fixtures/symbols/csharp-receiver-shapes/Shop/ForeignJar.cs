namespace Shop.Foreign;

public class Jar
{
    public void Seal()
    {
    }
}

public class ForeignCaller
{
    public void Run()
    {
        var jar = new Jar();
        jar.Seal();
    }
}
