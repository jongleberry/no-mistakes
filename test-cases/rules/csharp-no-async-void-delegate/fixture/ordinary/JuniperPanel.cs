using System.Collections.Generic;
using System.Threading.Tasks;
using Microsoft.Maui.Controls;
using Microsoft.Maui.ApplicationModel;

class JuniperPanel
{
    Command Refresh { get; } = new(async () => await Task.Yield());

    void Bind()
    {
        var rows = new Command<List<string>>(async value => await Task.Yield());
        var load = new Command(execute: async () => await Task.Yield());
        MainThread.BeginInvokeOnMainThread(action: async () => await Task.Yield());
        Command next = new(async () => await Task.Yield());
        var save = new Command(canExecute: () => true, execute: async () => await Task.Yield());
    }
}
