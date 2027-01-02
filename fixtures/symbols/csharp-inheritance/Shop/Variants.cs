namespace Shop;

public class CustomJar : BigJar { public override void Seal() {} }
public partial class HiddenJar { public new void Seal() {} }
public class SmallJar : HiddenJar {}
public class UnknownJar : ExternalContainer {}
public interface IExternalJar : IExternalContainer {}
