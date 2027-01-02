namespace Shop;

public class SiblingWrapped
{
    public void Run(bool flag)
    {
        var item = flag ? Wrap(new Vessel()) : Wrap(new Goblet());
        item.Seal();
    }
}
