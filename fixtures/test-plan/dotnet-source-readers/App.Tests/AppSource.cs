using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.CompilerServices;

internal static class AppSource
{
    internal static string Read(params string[] relativeParts) =>
        File.ReadAllText(Locate(relativeParts));

    internal static string Locate(params string[] relativeParts) =>
        LocateFromSource(SourceFile(), relativeParts);

    internal static string LocateFromSource(string sourceFile, params string[] relativeParts) =>
        FindFile(new DirectoryInfo(Path.GetDirectoryName(sourceFile)!), Prefixed(relativeParts));

    private static string SourceFile([CallerFilePath] string sourceFile = "") => sourceFile;

    private static string[] Prefixed(string[] relativeParts)
    {
        var parts = new List<string> { "App" };
        foreach (var part in relativeParts)
        {
            if (!string.IsNullOrEmpty(part)) parts.Add(part);
        }
        return parts.ToArray();
    }

    private static string FindFile(DirectoryInfo start, params string[] parts)
    {
        for (var directory = start; directory is not null; directory = directory.Parent)
        {
            var candidate = Path.Combine(new[] { directory.FullName }.Concat(parts).ToArray());
            if (File.Exists(candidate)) return candidate;
        }
        throw new FileNotFoundException();
    }
}
