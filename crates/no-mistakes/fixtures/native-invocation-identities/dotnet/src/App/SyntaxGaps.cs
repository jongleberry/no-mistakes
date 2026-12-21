namespace Demo.App;

public class SyntaxGaps
{
    public void BrokenUnrelated()
    {
        var x = ;
    }

    public void HealthyAfterBroken()
    {
        Demo.Risky.Runner.Run();
    }

    public void BrokenRelevant()
    {
        Demo.Risky.Runner.Run( ;
    }
}
