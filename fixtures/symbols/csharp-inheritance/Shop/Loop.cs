namespace Shop;

public class Loop
{
    public void Use(BigJar[] jars) { foreach (var jar in jars) jar.Seal(); }
}
