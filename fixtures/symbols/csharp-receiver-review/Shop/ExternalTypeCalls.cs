using System;
using System.Collections.Generic;
using Review.Core;

namespace Review.Use;

public class ExternalTypeCalls
{
    public void Run(List<Jar> jars, System.IO.Stream stream, Jar jar)
    {
        jars.Add(jar);
        stream.Flush();
        Console.WriteLine("x");
    }
}
