using Review.Core;

namespace Review.Use;

public class SwitchLambdas
{
    private readonly Lid j = new();

    public System.Action[] Actions(object value) => value switch
    {
        _ => new System.Action[]
        {
            () => { if (value is Jar j) _ = j; },
            () => j.Seal(),
            () => { if (value is Lid j) _ = j; }
        }
    };
}
