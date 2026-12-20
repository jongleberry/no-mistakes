using static App.Lamp;
namespace App;

public class Beam
{
    public void Emit(Lamp lamp, ILamp bulb)
    {
        var sample = """some "Quoted()" text""";
        lamp.shine();
        gleam();
        @event();
        bulb.glow();
    }
}
