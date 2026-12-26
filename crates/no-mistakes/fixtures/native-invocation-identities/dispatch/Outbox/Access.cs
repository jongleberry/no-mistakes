using System;

namespace Outbox;

public static class Meter
{
    private static void Record(int number) {}
    public static void Record(long number) {}

    public static void Inside() { Record(1); }
}

public class Counter
{
    public void Run(int number, bool flag, string label)
    {
        Meter.Record(1);
        number.ToString();
        flag.ToString();
        label.Trim();
    }
}
