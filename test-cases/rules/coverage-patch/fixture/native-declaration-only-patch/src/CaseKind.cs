namespace Example;

/// <summary>Moderation outcome kind.</summary>
public enum CaseKind
{
    Report,
    Appeal,
}

public interface ICaseReader
{
    string Name { get; }
}
