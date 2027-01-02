using System.Threading.Tasks;

namespace Shop;

public class StoredGenericTask
{
    public async Task<int> Run()
    {
        var task = Task.FromResult<Vessel>(new Goblet());
        var item = await task;
        return item.Coat(1);
    }
}
