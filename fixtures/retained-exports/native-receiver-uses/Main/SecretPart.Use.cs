namespace Harbor;

public partial class SecretPart
{
    private readonly Hidden _self;
    public void Go() => _self.SecretCall();
}
