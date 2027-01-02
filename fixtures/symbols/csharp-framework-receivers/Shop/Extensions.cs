using System;

namespace Shop;

public static class Extensions
{
    public static string Shout(this string s) => s;
    public static int DoubleIt(this int n) => n * 2;
    public static string Describe(this Type type) => type.Name;
}
