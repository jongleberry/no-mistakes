using System;
using System.Threading.Tasks;
using Npgsql;
using Courier;

// A handler starts without a connection when the checkout is what failed.
public class FailedCheckouts
{
    public async Task CheckoutFailsClean(NpgsqlDataSource pool)
    {
        NpgsqlConnection conn;
        try
        {
            conn = await pool.OpenConnectionAsync();
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync();
            throw;
        }
        await conn.DisposeAsync();
    }

    public async Task<NpgsqlConnection> CheckoutReturnedClean(NpgsqlDataSource pool)
    {
        try
        {
            var conn = await pool.OpenConnectionAsync();
            // The caller releases it.
            return conn;
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync();
            throw;
        }
    }

    public async Task OpenFailsClean(NpgsqlDataSource pool)
    {
        var conn = pool.CreateConnection();
        try
        {
            await conn.OpenAsync();
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync();
            throw;
        }
        await conn.DisposeAsync();
    }

    public async Task ValidationFails(NpgsqlDataSource pool)
    {
        NpgsqlConnection conn;
        try
        {
            conn = await pool.OpenConnectionAsync();
            await conn.ReloadTypesAsync();
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync(); // reported: external-call
            throw;
        }
        await conn.DisposeAsync();
    }

    public async Task ThrowsAfterCheckout(NpgsqlDataSource pool)
    {
        try
        {
            var conn = await pool.OpenConnectionAsync();
            throw new InvalidOperationException(conn.Database);
        }
        catch (InvalidOperationException)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    public async Task CommandOnCheckout(NpgsqlDataSource pool)
    {
        try
        {
            (await pool.OpenConnectionAsync()).CreateCommand("select 1");
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    public async Task<object> ReturnedCommandOnCheckout(NpgsqlDataSource pool)
    {
        try
        {
            return (await pool.OpenConnectionAsync()).CreateCommand("select 1");
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync(); // reported: external-call
            throw;
        }
    }

    public async Task<OrderStore> CheckoutPassedToConstructor(NpgsqlDataSource pool)
    {
        try
        {
            return new OrderStore(await pool.OpenConnectionAsync());
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync(); // reported: external-call
            throw;
        }
    }
}
