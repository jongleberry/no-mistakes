namespace Review.Use;

public class TupleFields
{
    private static (int, int) a = a;

    public void Run()
    {
        _ = a.Item1;
    }
}
