using System;
using NUnit.Framework.Interfaces;
using Xunit;

namespace Shop.Tests;

public class RequiresDockerAttribute : FactAttribute
{
}

public sealed class NightlyAttribute : RequiresDockerAttribute
{
}

// Extends a package's attribute, which has no declaration to read.
public sealed class RequiresSqlAttribute : SkippableFactAttribute
{
}

public sealed class MatrixAttribute : Attribute, ITestBuilder
{
}

// A cycle does not compile, but it must not hang the planner.
public class FirstAttribute : SecondAttribute
{
}

public class SecondAttribute : FirstAttribute
{
}

public sealed class CasesAttribute<T> : TheoryAttribute
{
}
