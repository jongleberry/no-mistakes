using Review.Core;

namespace Review.Use;

public class ObjectCreationAccess
{
    public void Run()
    {
        _ = new Jar().Label;
        var callback = new Jar().Seal;
    }
}
