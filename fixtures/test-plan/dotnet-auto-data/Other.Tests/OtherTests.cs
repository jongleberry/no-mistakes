namespace Xunit { public sealed class FactAttribute : System.Attribute { } }

public class OtherTests { [Xunit.Fact] public void Other() {} }
