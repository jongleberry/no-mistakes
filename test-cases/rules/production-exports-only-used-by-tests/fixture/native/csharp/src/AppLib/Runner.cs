namespace AppLib;

public class Program
{
    public static void Main()
    {
        var service = new ProductionService();
        _ = service.Run();
    }
}
