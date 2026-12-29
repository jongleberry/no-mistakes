#if DEBUG
global using Imported;
#else
global using System.Text;
#endif

namespace Imported;
public class StringBuilder { public string Read() => "buffer instance"; }
