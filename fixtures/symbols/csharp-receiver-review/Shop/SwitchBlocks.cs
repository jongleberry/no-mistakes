using Review.Core;

namespace Review.Use;

public class SwitchBlocks
{
    private readonly Lid j = new();

    public void Run(object value)
    {
        switch (value)
        {
            default:
                { if (value is Jar j) _ = j; }
                { j.Seal(); }
                { if (value is not Lid j) return; _ = j; }
                break;
        }
    }
}
