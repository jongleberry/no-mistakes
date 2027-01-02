namespace Shop;

public class ParamsArray
{
    public string Read(params Jar[] jars) => jars[0].Message;
}
