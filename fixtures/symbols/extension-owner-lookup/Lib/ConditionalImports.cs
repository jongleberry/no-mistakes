using Tools;
#if DEBUG
using Home;
#else
using Imported;
#endif
namespace Away;
class ConditionalImports { public int Run(Widget w) => w.Read(); }
