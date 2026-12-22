using System.Data.Common;
using Npgsql;

class DeclaredTypeUse
{
    void Run(DbCommand parameter, NpgsqlConnection proven)
    {
        parameter.ExecuteReader();

        DbCommand local;
        local = null;
        local.ExecuteReader();

        DbCommand created = proven.CreateCommand();
        created.ExecuteReader();

        DbCommand made = MakeCommand();
        made.ExecuteReader();
    }
}
