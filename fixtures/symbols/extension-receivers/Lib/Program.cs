using Sample;
var widget = new Widget();
System.Console.WriteLine(Literal.Run(widget));
System.Console.WriteLine(Unknown.Run(widget));
System.Console.WriteLine(Outer.Inner.Run(new Outer.Widget()));
System.Console.WriteLine(Conditional.Run());
System.Console.WriteLine(Controls.Run(widget, "b"));
