namespace Harbor;
public class Beacon
{
    public override string ToString() => Signal();
    public string Signal() => "lit";
    public string Spare() => "Signal";
    public Buoy Marker { get; } = new();
}
public record Buoy(int Depth);
