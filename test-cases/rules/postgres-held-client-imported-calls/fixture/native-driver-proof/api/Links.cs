using System.Threading.Tasks;
using Acme.Devices;

namespace Acme.Api;

public class Links
{
    private readonly ILinkFactory _links;

    public Links(ILinkFactory links)
    {
        _links = links;
    }

    public void Check()
    {
        using var link = _links.CreateConnection();
        link.Open();
    }
}
