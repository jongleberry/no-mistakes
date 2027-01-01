namespace Harbor;
public interface IProbe { void Align(); int Index { get; } }
public interface ISensor : IProbe { void ClearDial(); }
public partial class Sensor : ISensor { }
public interface IReader<T> { T Sample(); }
