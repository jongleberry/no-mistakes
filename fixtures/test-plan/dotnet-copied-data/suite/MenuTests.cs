using System;
using System.IO;
using System.Text.Json;
using Xunit;

public class MenuTests {
    [Fact]
    public void Tea() {
        var path = Path.Combine(AppContext.BaseDirectory, "data", "tea.json");
        Assert.Equal(3, JsonSerializer.Deserialize<int>(File.ReadAllText(path)));
    }
}
