namespace Sample;

public class Startup(string name)
{
    public required string Label { get; init; }
    public string[] Names(string[] rest)
    {
        var partial = new System.Collections.Generic.List<string>();
        partial.Add(name);
        return ["""demo""", .. rest];
    }
}
