using System.Threading.Tasks;

namespace Acme.Api;

// Usings.cs has "global using Npgsql;", so this file needs no using of its own.
public class Orders
{
    private readonly NpgsqlDataSource _dataSource;

    public Orders(NpgsqlDataSource dataSource)
    {
        _dataSource = dataSource;
    }

    public async Task ShipAsync()
    {
        await using var connection = await _dataSource.OpenConnectionAsync();
        await connection.CloseAsync();
    }
}
