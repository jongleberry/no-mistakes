using Npgsql;

namespace Orders;

// Code that nothing can judge, then cleanup that releases: the outer handler holds nothing.
public class InnerCleanupReleases
{
    public async Task HandlerThenFinally(NpgsqlDataSource pool, ILogger log)
    {
        var conn = await pool.OpenConnectionAsync();
        try
        {
            try
            {
                await conn.ReloadTypesAsync();
            }
            catch (Exception)
            {
                log.Warn("failed");
            }
            finally
            {
                await conn.DisposeAsync();
            }
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync();
        }
    }

    public async Task AwaitUsing(NpgsqlDataSource pool, int[] items)
    {
        var conn = await pool.OpenConnectionAsync();
        try
        {
            await using (conn)
            {
                foreach (var item in items)
                {
                }
            }
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync();
        }
    }

    public async Task StatementBeforeFinally(NpgsqlDataSource pool, ILogger log)
    {
        var conn = await pool.OpenConnectionAsync();
        try
        {
            await conn.ChangeDatabaseAsync("orders");
            try
            {
                log.Warn("start");
            }
            finally
            {
                await conn.DisposeAsync();
            }
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }
}
