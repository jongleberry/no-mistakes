namespace Pottery;

public interface IClay
{
    void Stamp<T>(T pattern);
    bool Dry { get; }
}
