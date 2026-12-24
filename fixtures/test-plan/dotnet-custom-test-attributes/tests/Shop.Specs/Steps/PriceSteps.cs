using Reqnroll;

[Binding]
public class PriceSteps
{
    [Given("a net price of {int}")]
    public void GivenNet(int net)
    {
    }

    [Then("the price with tax is {int}")]
    public void ThenTax(int gross)
    {
    }
}
