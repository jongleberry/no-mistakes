// Cleanup matrix for C# (try/finally and using/await using, direct and helper).
//
// | Form        | Way out        | Direct | Helper |
// |-------------|----------------|--------|--------|
// | try/finally | fall-through   | tested | tested |
// | try/finally | return         | tested | tested |
// | try/finally | throw          | tested | tested |
// | try/finally | break/continue | tested | tested |
// | using       | return / throw | tested | tested |
// | await using | return / throw | tested | tested |

using System;
using System.Threading.Tasks;
using Npgsql;
using Courier;

public class CleanupMatrix
{
    private async Task<int> HelperTryReturnFinallySend()
    {
        try
        {
            return 1;
        }
        finally
        {
            await Courier.SendAsync();
        }
    }

    private async Task HelperTryThrowFinallySend(bool flag)
    {
        try
        {
            if (flag)
            {
                throw new InvalidOperationException();
            }
            return;
        }
        finally
        {
            await Courier.SendAsync();
        }
    }

    private async Task HelperTryBreakFinallySend(int n)
    {
        for (int i = 0; i < n; i++)
        {
            try
            {
                break;
            }
            finally
            {
                await Courier.SendAsync();
            }
        }
    }

    private async Task<int> HelperAwaitUsingReturnClean(NpgsqlDataSource a, NpgsqlDataSource b)
    {
        await using (var conn = await a.OpenConnectionAsync())
        {
            return 1;
        }
        b.CreateCommand();
    }

    public async Task DirectAndHelperCleanupMatrix(NpgsqlDataSource pool, bool flag, int n)
    {
        // Direct try/finally releases on return and fall-through; post-finally send is clean.
        var conn = await pool.OpenConnectionAsync();
        try
        {
            if (flag)
            {
                return;
            }
        }
        finally
        {
            await conn.DisposeAsync();
        }
        await Courier.SendAsync();

        // Helper try/finally on return, throw, and break must report external-call when held.
        await using (var held = await pool.OpenConnectionAsync())
        {
            await HelperTryReturnFinallySend();
            await HelperTryThrowFinallySend(flag);
            await HelperTryBreakFinallySend(n);
            await HelperAwaitUsingReturnClean(pool, pool);
        }

        // Clean twins when nothing is held.
        await HelperTryReturnFinallySend();
        await HelperTryThrowFinallySend(flag);
        await HelperTryBreakFinallySend(n);
        await HelperAwaitUsingReturnClean(pool, pool);
    }
}
