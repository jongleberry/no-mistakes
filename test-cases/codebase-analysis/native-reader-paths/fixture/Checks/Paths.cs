using System.IO;

namespace Fixtures
{
    public static class Paths
    {
        public static string Locate(string path) => path;
        public static string Locate(string folder, string file) => Path.Combine(folder, file);
    }
}
