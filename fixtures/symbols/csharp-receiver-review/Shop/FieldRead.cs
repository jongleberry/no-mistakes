using Review.Core;

namespace Review.Use;

public class FieldRead
{
    private readonly Jar jar = new();

    public string Read() => this.jar.Label;
}
