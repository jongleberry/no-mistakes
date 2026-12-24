using System.Threading.Tasks;

namespace Acme.Api;

public class Invoices
{
    private readonly Npgsql.NpgsqlDataSource _dataSource;

    public Invoices(Npgsql.NpgsqlDataSource dataSource)
    {
        _dataSource = dataSource;
    }

    // Takes a second connection while it still holds the first.
    public async Task CopyAsync()
    {
        await using var source = await _dataSource.OpenConnectionAsync();
        await using var target = await _dataSource.OpenConnectionAsync();
    }
}
