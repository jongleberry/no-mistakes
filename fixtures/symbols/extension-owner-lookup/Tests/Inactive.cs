using Tools;
namespace Checks;
class Inactive
{
    void Run()
    {
#if false
        new object().Read();
#endif
#if DEBUG
        new object().ToString();
#endif
    }
}
