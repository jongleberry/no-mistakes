using Microsoft.Maui.ApplicationModel;
using Microsoft.Maui.Controls;
using System.Threading.Tasks;

class AlderPanel
{
    void Launch()
    {
        MainThread.
            BeginInvokeOnMainThread(() => _ = Task.CompletedTask);
        var refresh = new Command(delegate { _ = Task.CompletedTask; });
    }

    Command Build() => new(() => _ = Task.CompletedTask);
    Command Next => new(() => _ = Task.CompletedTask);

    void Bind(AlderPanel? dispatcher)
    {
        Command? action = new(() => _ = Task.CompletedTask);
        dispatcher?.
            BeginInvokeOnMainThread(() => _ = Task.CompletedTask);
    }

    void BeginInvokeOnMainThread(System.Action action) => action();

    async Task<Command> Later() => new(() => _ = Task.CompletedTask);
}
