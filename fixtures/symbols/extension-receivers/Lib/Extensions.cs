namespace Sample;
public static class Extensions
{
    public static string Read(this Widget widget, int value) => "integer extension";
    public static string Read(this Outer.Widget widget) => "nested extension";
    public static string Read(this object buffer) => "buffer extension";
}
