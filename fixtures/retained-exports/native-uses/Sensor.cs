namespace Harbor;
public partial class Sensor
{
    public void Align() { }
    public int Index => 0;
    public void ClearDial() { }
    public void Untouched() { }
}
public class Lease : System.IComparable<int>
{
    public int CompareTo(int other) => 0;
}
public class Reader : Harbor.IReader<int>
{
    public int Sample() => 1;
    public void AlignOther() { }
}
