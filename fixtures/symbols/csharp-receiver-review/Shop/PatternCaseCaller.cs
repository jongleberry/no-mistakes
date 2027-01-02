using Review.Core;

namespace Review.Use;

public class PatternCaseCaller
{
    public void Switch(object value)
    {
        switch (value)
        {
            case Jar j:
                j.Seal();
                break;
        }
    }
}
