namespace Company.Core.Tests;

public class QualifiedAttributeTests
{
    [global::Xunit.Fact ]
    public void Global_qualified_with_space_works() {}

    [FactAttribute]
    public void Suffixed_fact_attribute_works() {}
}
