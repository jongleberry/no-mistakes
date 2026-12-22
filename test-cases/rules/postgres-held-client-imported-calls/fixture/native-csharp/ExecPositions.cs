using System;
using System.Threading.Tasks;
using Npgsql;
using Courier;

public class ExecPositions
{
    private readonly NpgsqlDataSource _pool;

    public ExecPositions(NpgsqlDataSource pool)
    {
        _pool = pool;
        using var conn = pool.OpenConnection();
        Courier.Send();
    }

    public int Count
    {
        get
        {
            using var conn = _pool.OpenConnection();
            Courier.Send();
            return 1;
        }
    }

    public async Task LocalFnAndLambda(NpgsqlDataSource pool)
    {
        async Task LocalWork()
        {
            await using var conn = await pool.OpenConnectionAsync();
            await Courier.SendAsync();
        }

        Func<Task> lambda = async () =>
        {
            await using var conn = await pool.OpenConnectionAsync();
            await Courier.SendAsync();
        };

        await LocalWork();
        await lambda();
    }

    public async Task CreateConnectionClosedUntilOpen(NpgsqlDataSource pool)
    {
        var closedOnly = pool.CreateConnection();
        await Courier.SendAsync();
        await closedOnly.DisposeAsync();

        var opened = pool.CreateConnection();
        await Courier.SendAsync();
        await opened.OpenAsync();
        await Courier.SendAsync();
        await opened.DisposeAsync();
        await Courier.SendAsync();

        using (var scoped = pool.CreateConnection())
        {
            await Courier.SendAsync();
            scoped.Open();
            await Courier.SendAsync();
        }
        await Courier.SendAsync();
    }

    public async Task DynamicReceiverWithDriver()
    {
        await GetPool().OpenConnectionAsync();
    }
}
