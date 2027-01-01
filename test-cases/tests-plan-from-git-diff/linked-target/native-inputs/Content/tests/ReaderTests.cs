using Xunit;
public class ReaderTests { [Fact] public void Read() { Assert.Equal(42, int.Parse(System.IO.File.ReadAllText("item.txt"))); } }
