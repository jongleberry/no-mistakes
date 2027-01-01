namespace Pottery;

public class Bucket
{
    public bool Dry => true;
    private Bucket Fill(Slip slip) => this;

    public bool Check()
    {
        var result = Fill(new Slip());
        return result.Dry;
    }
}
