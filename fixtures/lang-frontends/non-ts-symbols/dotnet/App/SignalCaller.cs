namespace App;

public partial class Beacon
{
    public void Send() => this.Flash();
}

public class Decoy
{
    void Blink() { }
    void Send() => this.Blink();
}
