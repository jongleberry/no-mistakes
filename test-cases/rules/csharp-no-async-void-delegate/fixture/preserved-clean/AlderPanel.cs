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
}
