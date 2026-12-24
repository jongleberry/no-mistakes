using Xunit.Sdk;

namespace Orders.Tests;

// A hook that runs around a test, not a test.
public class TransactionalAttribute : BeforeAfterTestAttribute
{
}
