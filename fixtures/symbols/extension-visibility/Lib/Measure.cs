namespace Meters;
public static class Measure
{
    public static int Read(this int value) => value;
    public static int Read(this Gauge gauge) => 42;
}
