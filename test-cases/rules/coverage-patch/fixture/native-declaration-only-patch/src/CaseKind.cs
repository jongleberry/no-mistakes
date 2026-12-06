namespace Example;

public enum CaseKind
{
    Report,
    Appeal,
}

public interface ICaseReader
{
    string Name { get; }
}
