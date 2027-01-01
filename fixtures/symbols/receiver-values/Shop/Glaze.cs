namespace Shop;

public partial class Glaze
{
    public Glaze Configure() => this;
    private class Brush
    {
        public Brush Configure() => this;
        public void Polish() { }
    }
    public void Plain() { }
    public void Instance() { }
    public void Static() { }
    public void Delayed() { }
    public void Deferred() { }
    public void Named() { }
    public void Full() { }
    public void ConditionalNull() { }
    public void CoalescedNull() { }
    public void SwitchNull() { }
}
