using System;
using System.Threading.Tasks;
using Npgsql;
using Courier;

// An error partway through a nested block skips the release that follows it.
public class NestedErrors
{
    public async Task ReleaseSkippedInsideBranch(NpgsqlDataSource pool, bool flag)
    {
        try
        {
            if (flag)
            {
                var conn = await pool.OpenConnectionAsync();
                await Validate(conn);
                await conn.DisposeAsync();
            }
        }
        catch (Exception)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    public async Task ScopedInsideBranchClean(NpgsqlDataSource pool, bool flag)
    {
        try
        {
            if (flag)
            {
                await using var conn = await pool.OpenConnectionAsync();
                await Validate(conn);
            }
        }
        catch (Exception)
        {
            await Courier.SendAsync();
        }
    }

    public async Task ScopedInsideTryClean(NpgsqlDataSource pool)
    {
        try
        {
            await using var conn = await pool.OpenConnectionAsync();
            await Validate(conn);
        }
        catch (Exception)
        {
            await Courier.SendAsync();
        }
    }

    public async Task ReleaseSkippedInsideUsing(NpgsqlDataSource pool, IDisposable scope)
    {
        try
        {
            using (scope)
            {
                var conn = await pool.OpenConnectionAsync();
                await Validate(conn);
                await conn.DisposeAsync();
            }
        }
        catch (Exception)
        {
            pool.CreateCommand("select 1"); // reported: held-pool-query
        }
    }

    public async Task NullCheckedReleaseClean(NpgsqlDataSource pool, IDisposable scope)
    {
        try
        {
            using (scope)
            {
                NpgsqlConnection conn = null;
                try
                {
                    conn = await pool.OpenConnectionAsync();
                    await Validate(conn);
                }
                finally
                {
                    if (conn != null)
                    {
                        await conn.DisposeAsync();
                    }
                }
            }
        }
        catch (Exception)
        {
            await Courier.SendAsync();
        }
    }

    public async Task PatternCheckedReleaseClean(NpgsqlDataSource pool, bool flag)
    {
        NpgsqlConnection conn = null;
        if (flag)
        {
            conn = await pool.OpenConnectionAsync();
        }
        if (conn is not null)
        {
            await conn.DisposeAsync();
        }
        await Courier.SendAsync();
    }

    public async Task<int> ReturnsInsideTryClean(NpgsqlDataSource pool)
    {
        try
        {
            await using var conn = await pool.OpenConnectionAsync();
            return await Validate(conn);
        }
        catch (Exception)
        {
            await Courier.SendAsync();
            throw;
        }
    }

    // A helper call never counts as a release, so a short-circuited one cannot clear the hold.
    public async Task ConditionalHelperRelease(NpgsqlDataSource pool, bool flag)
    {
        var conn = await pool.OpenConnectionAsync();
        var released = flag && ReleaseAndReturnTrue(conn);
        await Courier.SendAsync(); // reported: external-call
        await conn.DisposeAsync();
    }

    public async Task DirectReleaseClean(NpgsqlDataSource pool, bool flag)
    {
        var conn = await pool.OpenConnectionAsync();
        conn.Dispose();
        var released = flag && ReleaseAndReturnTrue(conn);
        await Courier.SendAsync();
    }

    private bool ReleaseAndReturnTrue(NpgsqlConnection conn)
    {
        conn.Dispose();
        return true;
    }

    private async Task Validate(NpgsqlConnection conn)
    {
        await conn.ReloadTypesAsync();
    }
}
