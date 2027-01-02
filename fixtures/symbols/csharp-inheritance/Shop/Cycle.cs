namespace Shop;

public class CycleA : CycleB {}
public class CycleB : CycleA {}
public class CycleCall
{
    public void Use(CycleA a) => a.Seal();
}
