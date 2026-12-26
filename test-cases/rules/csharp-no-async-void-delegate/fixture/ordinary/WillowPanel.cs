using Microsoft.Maui.Controls;
using System.Threading.Tasks;

class WillowPanel
{
    Command Refresh { get; }

    WillowPanel()
    {
        Refresh = new(async () => await Task.Yield());
    }
}
