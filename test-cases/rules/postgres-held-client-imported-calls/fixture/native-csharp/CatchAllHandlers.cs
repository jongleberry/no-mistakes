using System;
using System.Threading.Tasks;
using Npgsql;
using Courier;

/// A handler that takes every error and releases leaves nothing held for an outer handler.
public class CatchAllHandlers
{
    public async Task CatchExceptionClean(NpgsqlDataSource pool, int[] ids)
    {
        try
        {
            foreach (var id in ids)
            {
                var conn = await pool.OpenConnectionAsync();
                try
                {
                    await Validate(conn);
                }
                catch (Exception)
                {
                    await conn.DisposeAsync();
                    throw;
                }
                await conn.DisposeAsync();
            }
        }
        catch (Exception)
        {
            await Courier.SendAsync();
        }
    }

    public async Task CatchNamedExceptionClean(NpgsqlDataSource pool, int[] ids)
    {
        try
        {
            foreach (var id in ids)
            {
                var conn = await pool.OpenConnectionAsync();
                try
                {
                    await Validate(conn);
                }
                catch (System.Exception error)
                {
                    Log.Error(error);
                    await conn.DisposeAsync();
                    throw;
                }
                await conn.DisposeAsync();
            }
        }
        catch (Exception)
        {
            await Courier.SendAsync();
        }
    }

    public async Task BareCatchClean(NpgsqlDataSource pool, int[] ids)
    {
        try
        {
            foreach (var id in ids)
            {
                var conn = await pool.OpenConnectionAsync();
                try
                {
                    await Validate(conn);
                }
                catch
                {
                    await conn.DisposeAsync();
                    throw;
                }
                await conn.DisposeAsync();
            }
        }
        catch (Exception)
        {
            await Courier.SendAsync();
        }
    }

    public async Task ThrowReachesTheHandlerClean(NpgsqlDataSource pool, int[] ids)
    {
        try
        {
            foreach (var id in ids)
            {
                var conn = await pool.OpenConnectionAsync();
                try
                {
                    throw new InvalidOperationException("empty");
                }
                catch
                {
                    await conn.DisposeAsync();
                    throw;
                }
                await conn.DisposeAsync();
            }
        }
        catch (Exception)
        {
            await Courier.SendAsync();
        }
    }

    public async Task LogInFinallyClean(NpgsqlDataSource pool, int[] ids)
    {
        try
        {
            foreach (var id in ids)
            {
                var conn = await pool.OpenConnectionAsync();
                try
                {
                    await Validate(conn);
                }
                finally
                {
                    Log.Info("done");
                    await conn.DisposeAsync();
                }
            }
        }
        catch (Exception)
        {
            await Courier.SendAsync();
        }
    }

    public async Task CatchOneType(NpgsqlDataSource pool, int[] ids)
    {
        try
        {
            foreach (var id in ids)
            {
                var conn = await pool.OpenConnectionAsync();
                try
                {
                    await Validate(conn);
                }
                catch (TimeoutException)
                {
                    await conn.DisposeAsync();
                    throw;
                }
                await conn.DisposeAsync();
            }
        }
        catch (Exception)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    public async Task CatchWithFilter(NpgsqlDataSource pool, int[] ids)
    {
        try
        {
            foreach (var id in ids)
            {
                var conn = await pool.OpenConnectionAsync();
                try
                {
                    await Validate(conn);
                }
                catch (Exception error) when (IsTransient(error))
                {
                    await conn.DisposeAsync();
                    throw;
                }
                await conn.DisposeAsync();
            }
        }
        catch (Exception)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    private async Task Validate(NpgsqlConnection conn)
    {
        await conn.ReloadTypesAsync();
    }
}
