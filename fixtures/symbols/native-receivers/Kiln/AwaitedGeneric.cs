using System.Threading.Tasks;

namespace Pottery;

public class AwaitedGeneric
{
    public async Task<int> Run()
    {
        var item = await Task.FromResult<Vessel>(new Goblet());
        return item.Coat(1);
    }
}
