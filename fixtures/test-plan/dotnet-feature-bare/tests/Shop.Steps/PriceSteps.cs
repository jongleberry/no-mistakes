using Reqnroll;
using Shop;

namespace Shop.Steps;

[Binding]
public class PriceSteps
{
    [Then("the total is {int}")]
    public void TheTotalIs(int total) => Price.Total(total);
}
