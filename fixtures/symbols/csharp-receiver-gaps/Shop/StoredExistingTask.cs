using System.Threading.Tasks;

namespace Shop;

public class StoredExistingTask
{
    private static Vessel Make() => new Vessel();

    public async Task Run(Vessel param)
    {
        var existing = new Vessel();
        var localTask = Task.FromResult(existing);
        var fromLocal = await localTask;
        fromLocal.StoredArg();

        var paramTask = Task.FromResult(param);
        var fromParam = await paramTask;
        fromParam.StoredParam();

        Vessel declared = new Vessel();
        var declaredTask = Task.FromResult(declared);
        var fromDeclared = await declaredTask;
        fromDeclared.StoredDeclared();

        var factoryTask = Task.FromResult(Make());
        var fromFactory = await factoryTask;
        fromFactory.StoredFactory();
    }
}
