namespace Sample;
class Controls
{
    public static string Run(Widget widget, string text) =>
        widget.Read() + ", " + widget.Read("a") + ", " + widget.Read(text);
}
