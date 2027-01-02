namespace Shop;

public class Indexer
{
    public string this[params Jar[] jars] => jars[0].Message;
}
