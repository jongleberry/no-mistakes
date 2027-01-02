namespace Shop;

public class VerbatimAlias
{
    public void DeclaredPlain(Vessel source)
    {
        var item = source;
        @item.VerbatimRead();
    }

    public void DeclaredVerbatim(Vessel source)
    {
        var @item = source;
        @item.VerbatimAlias();
    }
}
