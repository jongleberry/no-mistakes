using Npgsql;

namespace Orders;

// Cleanup around code that nothing can judge. The outer handler holds nothing unless marked reported.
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

    public async Task ReleasedInBodyAndFinally(NpgsqlDataSource pool, int[] items)
    {
        var conn = await pool.OpenConnectionAsync();
        try
        {
            try
            {
                foreach (var item in items)
                {
                }
                await conn.DisposeAsync();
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

    public async Task ReleasedInBodyAndByUsing(NpgsqlDataSource pool, int[] items)
    {
        var conn = await pool.OpenConnectionAsync();
        try
        {
            await using (conn)
            {
                foreach (var item in items)
                {
                }
                await conn.DisposeAsync();
            }
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync();
        }
    }

    public async Task CheckoutInOuterTry(NpgsqlDataSource pool, int[] items, bool ready)
    {
        try
        {
            var conn = await pool.OpenConnectionAsync();
            if (ready)
            {
                foreach (var item in items)
                {
                }
                await conn.DisposeAsync();
            }
            else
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
