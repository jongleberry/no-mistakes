namespace Pottery;

public partial class Wheel
{
    private readonly IClay clay;
    public Wheel(IClay clay) => this.clay = clay;
}
