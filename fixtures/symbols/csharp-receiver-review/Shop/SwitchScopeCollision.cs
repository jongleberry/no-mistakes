using Review.Core;

namespace Review.Use;

public class SwitchScopeCollision
{
    public void Run(object value)
    {
        switch (value)
        {
            case Jar j:
                break;
            case Lid j:
                j.Seal();
                break;
        }
    }
}
