using System.IO;
using System.Text;

static class Reader
{
    public static string Read(string path, string label = "") =>
        File.ReadAllText(encoding: Encoding.UTF8, path: path);
}
