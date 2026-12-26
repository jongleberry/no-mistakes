#if CUSTOM_BUILD
using static Desk.Alternate;
using Output = Desk.Alternate;
using Desk;
#else
using static System.Console;
using Output = System.Console;
using System;
#endif

namespace Desk
{
    public static class Alternate
    {
        public static void WriteLine(string message) {}
    }

    public static class Console
    {
        public static void WriteLine(string message) {}
    }
}

namespace Counter
{
    public class ImportCheck
    {
        public void Run()
        {
            WriteLine("open");
            Output.WriteLine("closed");
            Console.WriteLine("pending");
            Desk.Alternate.WriteLine("confirmed");
        }
    }
}
