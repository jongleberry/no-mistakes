using Xunit;
namespace Shop;

public class JarTests
{
    [Fact] public void Seals() => new GiantJar().Seal();
}
