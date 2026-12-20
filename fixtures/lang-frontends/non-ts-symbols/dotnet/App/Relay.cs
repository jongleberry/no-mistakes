namespace App;

public class Relay
{
    public void Forward(Callback action) => action();
}
