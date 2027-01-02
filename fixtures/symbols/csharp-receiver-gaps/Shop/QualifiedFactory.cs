namespace Shop;

public class QualifiedFactory
{
    private static QualifiedFactory GetShop() => new QualifiedFactory();
    public QualifiedFactory Maker => this;
    public object Create() => new object();

    public void Run()
    {
        var direct = Shop.Maker.Create();
        direct.Polish();

        var global = global::Shop.Maker.Create();
        global.GlobalPolish();

        var generic = Shop.GenericMaker<int>.Create();
        generic.GenericPolish();

        var ignored = GetShop().Maker.Create();
        ignored.NotStatic();

        var alsoIgnored = GetShop().Create();
        alsoIgnored.NotStatic();
    }
}
