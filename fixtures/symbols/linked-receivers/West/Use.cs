using System.Threading.Tasks;

namespace Workshop;

public class Other : Shared {}

public partial class Shared
{
    public async Task Run(bool flag, Task<Shared> task)
    {
        var choice = flag ? new Shared() : new Other();
        choice.Branch();
        choice.Hidden();
        tool.Field();
        var first = Make();
        first.Sibling();
        var second = this.Make();
        second.Qualified();
        var configured = await Shared.CreateAsync().ConfigureAwait(false);
        configured.Configured();
        var instance = await Fetch().ConfigureAwait(false);
        instance.Instance();
        var pending = Fetch();
        var result = await pending;
        result.Pending();
        var completed = Task.FromResult(new Shared());
        var value = await completed;
        value.Completed();
        var parameter = await task.ConfigureAwait(false);
        parameter.Parameter();
    }
}

public class Wrapper
{
    public void Run()
    {
        var wrapped = Wrap(new Shared());
        wrapped.Wrapped();
    }
    private dynamic Wrap(Shared input) => input;
}
