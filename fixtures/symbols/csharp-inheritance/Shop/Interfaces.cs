namespace Shop;

public interface ILabelled : IDefault {}
public class Labelled : IDefault {}
public static class Labels
{
    public static void Use(Labelled jar) => ((IDefault)jar).Label();
}
