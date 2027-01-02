namespace Shop;

public class CustomJar : BigJar { public override void Seal() {} }
public partial class HiddenJar { public new void Seal() {} }
public class SmallJar : HiddenJar {}
public class UnknownJar : ExternalContainer {}
public interface IExternalJar : IExternalContainer {}
public class OverloadJar : Containers.Jar
{
    public void Seal(int n) {}
    public void Latch(int n) {}
}
public class DeepOverloadJar : BigJar { public void Seal(int n) {} }
public class ShadowJar : BigJar { public void Seal() {} }
public class ProtectedJar : BigJar { protected new void Seal() {} }
