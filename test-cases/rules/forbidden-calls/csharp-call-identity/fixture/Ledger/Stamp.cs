namespace Ledger;

public class Stamp
{
    public Stamp(int id) {}
    public static void Mark(int id) {}
    public static void Mark(string label) {}
    public static void Forward() => Mark(2);
}
