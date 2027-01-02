namespace ShadowField;

public class FieldCaller
{
    private readonly FieldTarget System = new();

    public string Run() => System.Combine("a", "b");
}
