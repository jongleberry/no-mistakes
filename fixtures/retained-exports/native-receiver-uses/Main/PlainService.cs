namespace Harbor;

public class PlainService
{
    public void LocalShadow() { }
    public void ParamShadow() { }
    public void WrongNamespacePart() { }
    public void WrongProjectPart() { }

    private class Hidden
    {
        public void PrivateNested() { }
    }
}
