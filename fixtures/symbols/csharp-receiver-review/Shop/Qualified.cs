namespace Review.Use;

public class Qualified
{
    public void Run() => Review.Core.Tools.Close();
    public void RunNested() => global::Review.Core.Tools.Inner.Lock();
}
