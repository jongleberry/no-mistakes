using System;
using System.Diagnostics;
using NUnit.Framework;

public class Helpers
{
    [Obsolete]
    public void Old()
    {
    }

    [Conditional("DEBUG")]
    public void Trace()
    {
    }

    [Property("Owner", "shop")]
    public void Described()
    {
    }

    [Latest]
    [Artifact]
    public void Publish()
    {
    }
}
