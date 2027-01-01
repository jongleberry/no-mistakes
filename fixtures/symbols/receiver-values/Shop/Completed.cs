using System.Threading.Tasks;

namespace Shop;

public class Completed
{
    public async Task Run()
    {
        var named = await Task.FromResult(result: new Glaze());
        named.Named();
        var full = await global::System.Threading.Tasks.Task.FromResult(new Glaze());
        full.Full();
    }

    public void First(Bowl source) { var item = source; }
    public void Second(Cup source) { var item = source; item.Scoped(); }
}
