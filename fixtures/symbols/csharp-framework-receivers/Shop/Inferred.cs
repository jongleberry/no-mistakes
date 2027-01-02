namespace Shop;

public class Inferred
{
    public void Read<T>(object x)
    {
        var s = "a";
        var verbatim = @"b";
        var raw = """c""";
        var text = $"a{x}";
        var letter = 'a';
        var number = 42;
        var price = 1.25m;
        var enabled = false;
        var type = typeof(T);
        var name = nameof(x);
        var size = sizeof(int);
        var zero = default(int);
        var cast = ((string)x);

        _ = s.Trim();
        _ = verbatim.Trim();
        _ = raw.Trim();
        _ = text.Trim();
        _ = letter.CompareTo('a');
        _ = number.ToString();
        _ = price.ToString();
        _ = enabled.ToString();
        _ = type.Name;
        _ = name.Length;
        _ = size.ToString();
        _ = zero.ToString();
        _ = cast.Trim();
    }
}
