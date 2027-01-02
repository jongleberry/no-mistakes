using Containers;
namespace Shop;

public class JarBox : Box<Jar> {}
public class BoxCall
{
    public void Use(JarBox box) => box.Store();
}
