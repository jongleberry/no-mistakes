using System.Threading.Tasks;

namespace Pottery;

public class AwaitedParameter
{
    public async Task<int> Run(Task<Vessel> pending)
    {
        var item = await pending;
        return item.Coat(1);
    }
}
