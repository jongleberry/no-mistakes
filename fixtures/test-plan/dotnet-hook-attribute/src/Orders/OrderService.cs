namespace Orders;

public class TransactionalAttribute : System.Attribute
{
}

public class OrderService
{
    [Transactional]
    public void Save(Shop.IPrice price)
    {
    }
}
