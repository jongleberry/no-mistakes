namespace Review.Use;

public class ExternalFactoryCaller
{
    public void Run(Repo repo)
    {
        var jar = repo.Load();
        jar.Seal();
    }
}
