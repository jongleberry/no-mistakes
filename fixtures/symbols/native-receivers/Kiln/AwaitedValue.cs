using System.Threading.Tasks;

namespace Pottery;

public class AwaitedValue
{
    public async Task<int> Run()
    {
        var item = await new ValueTask<Vessel>(new Vessel());
        return item.Coat(1);
    }
}
