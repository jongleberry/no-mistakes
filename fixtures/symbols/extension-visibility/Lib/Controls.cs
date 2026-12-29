namespace Meters;
public class Sensor { public int Read() => 5; }
public class Controls
{
    private readonly Sensor sensor = new();
    public int Run(Sensor other) => this.sensor.Read() + other.Read() + new Meters.Sensor().Read();
}
