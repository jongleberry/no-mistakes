namespace Harbor;

public partial class Worker
{
    public void ShadowLocal()
    {
        var _plain = new UnrelatedTarget();
        _plain.LocalShadow();
    }

    public void ShadowParam(UnrelatedTarget _plain)
    {
        _plain.ParamShadow();
    }

    public void TryCrossPart()
    {
        _otherNs.WrongNamespacePart();
        _otherProj.WrongProjectPart();
        _hidden.PrivateNested();
    }
}
