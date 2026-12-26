// A checkout before the outer `try`, with an inner handler that releases.
using System;
using System.Threading.Tasks;
using Npgsql;

public class CheckoutBeforeOuterTry
{
    public async Task SameTypeClean(NpgsqlDataSource pool)
    {
        var conn = await pool.OpenConnectionAsync();
        try
        {
            try
            {
                await conn.ReloadTypesAsync();
            }
            catch (NpgsqlException)
            {
                await conn.DisposeAsync();
                throw;
            }
            await conn.DisposeAsync();
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync();
        }
    }

    public async Task EveryErrorClean(NpgsqlDataSource pool)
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
                await conn.DisposeAsync();
                throw;
            }
            await conn.DisposeAsync();
        }
        catch (Exception)
        {
            await Courier.SendAsync();
        }
    }

    public async Task OtherType(NpgsqlDataSource pool)
    {
        var conn = await pool.OpenConnectionAsync();
        try
        {
            try
            {
                await conn.ReloadTypesAsync();
            }
            catch (NpgsqlException)
            {
                await conn.DisposeAsync();
                throw;
            }
            await conn.DisposeAsync();
        }
        catch (TimeoutException)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    public async Task UndecidedInBranch(NpgsqlDataSource pool, int[] items, bool flag)
    {
        var conn = await pool.OpenConnectionAsync();
        try
        {
            if (flag)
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

    public async Task StatementBeforeInnerTry(NpgsqlDataSource pool)
    {
        var conn = await pool.OpenConnectionAsync();
        try
        {
            await conn.ChangeDatabaseAsync("orders");
            try
            {
                await conn.ReloadTypesAsync();
            }
            catch (NpgsqlException)
            {
                await conn.DisposeAsync();
                throw;
            }
            await conn.DisposeAsync();
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }
}
