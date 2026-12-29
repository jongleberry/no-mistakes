namespace Numbers;
public static class Scale
{
    public static int Twice(this int value) => value * 2;
    public static int Twice(this int value, int a, int b = 1) => value * 2 + a + b;
    public static int Add(this int value, params int[] extras) => value;
}
