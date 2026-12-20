namespace App;

public interface ILamp
{
    void glow();
    int brightness { get; }
    private void hide() {}
}

public class Lamp
{
    public void shine() {}
    public static void gleam() {}
    public static void Quoted() {}
}
