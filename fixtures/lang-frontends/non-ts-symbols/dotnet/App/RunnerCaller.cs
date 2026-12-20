using static App.RunnerB;

namespace App;

public class RunnerCaller
{
    public string Invoke(App.RunnerB? maybeB)
    {
        var unusedType = typeof(RunnerA);
        var direct = new RunnerB();
        return RunnerB.Run() + maybeB.ToString() + direct.ToString() + Run() + unusedType.Name;
    }
}
