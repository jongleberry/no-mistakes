using System.Threading.Tasks;

namespace Pottery;

public class AwaitedLocal
{
    private static Task<Vessel> Fetch() => Task.FromResult(new Vessel());

    public async Task<int> Run()
    {
        var item = await Fetch();
        return item.Coat(1);
    }
}
