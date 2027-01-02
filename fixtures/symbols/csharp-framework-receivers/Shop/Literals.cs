namespace Shop;

public class Literals
{
    public void Read<T>(object x)
    {
        _ = "a".Trim();
        _ = @"a".Trim();
        _ = """a""".Trim();
        _ = $"a{x}".Trim();
        _ = $@"a{x}".Trim();
        _ = $"""a{x}""".Trim();
        _ = 'a'.CompareTo('b');
        _ = (1).ToString();
        _ = (-1).ToString();
        _ = (0xFFFF_FFFF).ToString();
        _ = (0b11u).ToString();
        _ = (7L).ToString();
        _ = (8UL).ToString();
        _ = (2.5).ToString();
        _ = (3.5f).ToString();
        _ = true.ToString();
        _ = typeof(T).Name;
        _ = ((string)x).Trim();
        _ = default(int).ToString();
        _ = default(int?).GetValueOrDefault();
        _ = nameof(x).Length;
        _ = sizeof(int).ToString();
    }
}
