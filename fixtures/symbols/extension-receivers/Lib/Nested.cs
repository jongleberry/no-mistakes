namespace Sample;
public class Outer
{
    public class Widget { }
    public class Inner
    {
        public static string Run(Widget widget) => widget.Read();
    }
}
