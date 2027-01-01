using System.Threading.Tasks;

namespace Pottery;

public class Awaited
{
    public async Task<int> Run()
    {
        var item = await Task.FromResult(new Vessel());
        return item.Coat(1);
    }
}
