public class Skip : System.Attribute {}
public class Global {
    [@Theory] public void BuildValue() {}
    [@Skip] public void BuildOther() {}
}
