using App;
[assembly: AssemblyHint]
[module: ModuleHint]

namespace App;

public class AssemblyHintAttribute : System.Attribute {}
public class ModuleHintAttribute : System.Attribute {}
public class TypeHintAttribute : System.Attribute {}
public class Tag {}
public class TagAttribute : System.Attribute {}
public class InputHintAttribute : System.Attribute {}
public class ResultHintAttribute : System.Attribute {}
public class QualifiedHintAttribute : System.Attribute {}
public class GenericHintAttribute<T> : System.Attribute {}
public class FirstHintAttribute : System.Attribute {}
public class LastHintAttribute : System.Attribute {
    public LastHintAttribute(int value) {}
}
public class UnusedAttribute : System.Attribute {}
public class AppAttribute : System.Attribute {}
public class ArgumentOnlyAttribute : System.Attribute {}

[TypeHint]
public class Annotated {
    [Tag]
    public void A1() {}

    [App.QualifiedHint]
    [GenericHint<int>]
    [FirstHint, LastHint(ArgumentOnly)]
    [return: ResultHint]
    public int Convert([InputHint] int value) => value;

    private const int ArgumentOnly = 1;
}
