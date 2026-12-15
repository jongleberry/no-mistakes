#if DEBUG
using FactAttribute = System.ObsoleteAttribute;

public class TestHelper
{
    [FactAttribute] public void Reset() {}
}
#endif
