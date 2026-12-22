using Billing.Routes;

namespace Billing.Tests;

public class InvoicesTests
{
    [Fact]
    public void ConstructsController()
    {
        var controller = new InvoicesController();
        _ = controller;
    }
}
