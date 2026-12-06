namespace Company.Core.Tests;

internal static class IndexerHelper
{
    public static int Read(int[,] grid, int row, int Theory) => grid[row, Theory];
}
