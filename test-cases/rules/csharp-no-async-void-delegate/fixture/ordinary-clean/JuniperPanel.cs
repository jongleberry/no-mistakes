using System.Collections.Generic;
using System.Threading.Tasks;
using Microsoft.Maui.Controls;
using Microsoft.Maui.ApplicationModel;

class JuniperPanel
{
    Command Refresh { get; } = new(() => _ = Task.CompletedTask);

    System.Lazy<Task> Work { get; } = new(async () => await Task.Yield());

    void Bind()
    {
        var rows = new Command<List<string>>(value => _ = Task.CompletedTask);
        var load = new Command(execute: () => _ = Task.CompletedTask);
        MainThread.BeginInvokeOnMainThread(action: () => _ = Task.CompletedTask);
        Command next = new(() => _ = Task.CompletedTask);
        var save = new Command(canExecute: () => true, execute: () => _ = Task.CompletedTask);
    }
}
