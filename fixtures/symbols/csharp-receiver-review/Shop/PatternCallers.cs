using Review.Core;

namespace Review.Use;

public class PatternCallers
{
    public void Run(object value)
    {
        if (value is Jar jar)
        {
            jar.Seal();
        }
    }
}
