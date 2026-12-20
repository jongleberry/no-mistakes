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
        for (var forAfter = 0; forAfter < 1; forAfter++) {}
        forAfter();
        foreach (var foreachAfter in new[] { 1 }) {}
        foreachAfter();
        using (var usingAfter = new System.IO.MemoryStream()) {}
        usingAfter();
        try {} catch (System.Exception catchAfter) {}
        catchAfter();
        for (var forInside = 0; forInside < 1; forInside++) { _ = forInside; }
        foreach (var foreachInside in new[] { 1 }) { _ = foreachInside; }
        using (var usingInside = new System.IO.MemoryStream()) { _ = usingInside; }
        try {} catch (System.Exception catchInside) { _ = catchInside; }
        foreach (var (tupleAfter, _) in new[] { (1, 2) }) {}
        tupleAfter();
        foreach (var (tupleInside, _) in new[] { (1, 2) }) { _ = tupleInside; }
    }
}
