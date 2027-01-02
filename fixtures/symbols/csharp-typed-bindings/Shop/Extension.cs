namespace Shop;

public static class JarExtensions
{
    extension(Jar j)
    {
        public string Read() => j.Message;
    }
}
