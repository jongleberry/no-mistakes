namespace App;

public interface ISignal
{
    void Pulse();
    int Level { get; }
    private void Reset() { }
    private int Offset => 0;
}

public partial class Beacon
{
    public void Flash() { }
    void Hidden() { }
}

public class Lantern
{
    public void Blink() { }
}
