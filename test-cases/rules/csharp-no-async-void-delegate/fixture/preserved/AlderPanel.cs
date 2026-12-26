using Microsoft.Maui.ApplicationModel;
using Microsoft.Maui.Controls;
using System.Threading.Tasks;

class AlderPanel
{
    void Launch()
    {
        MainThread.
            BeginInvokeOnMainThread(async () => await Task.Yield());
        var refresh = new Command(async delegate { await Task.Yield(); });
    }

    Command Build() => new(async () => await Task.Yield());
    Command Next => new(async () => await Task.Yield());

    void Bind(AlderPanel? dispatcher)
    {
        Command? action = new(async () => await Task.Yield());
        dispatcher?.
            BeginInvokeOnMainThread(async () => await Task.Yield());
    }

    void BeginInvokeOnMainThread(System.Action action) => action();

    async Task<Command> Later() => new(async () => await Task.Yield());
}
