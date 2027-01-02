namespace Harbor;

public partial class GenericWorker<T>
{
    public void Use() => _generic.GlobalCall();
}
