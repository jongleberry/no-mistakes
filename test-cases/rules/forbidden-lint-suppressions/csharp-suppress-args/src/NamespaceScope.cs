namespace SiblingA
{
    using System = Custom.FakeSystem;
    using MySuppress = System.Diagnostics.CodeAnalysis.SuppressMessageAttribute;
    using CodeAnalysisAlias = System.Diagnostics.CodeAnalysis;

    public class SampleA
    {
        [MySuppress("Design", "CA1001")]
        public void RunA() {}
    }
}

namespace SiblingB
{
    public class SampleB
    {
        [System.Diagnostics.CodeAnalysis.SuppressMessage("Design", "CA1001")]
        [MySuppress("Design", "CA1001")]
        [CodeAnalysisAlias.SuppressMessage("Design", "CA1001")]
        public void RunB() {}
    }
}

namespace Outer
{
    using CodeAnalysisAlias = System.Diagnostics.CodeAnalysis;

    namespace Inner
    {
        public class SampleInner
        {
            [CodeAnalysisAlias.SuppressMessage("Design", "CA1001")]
            public void RunInner() {}
        }
    }

    namespace InnerShadowed
    {
        using CodeAnalysisAlias = Custom.OtherAttrs;

        public class SampleShadowed
        {
            [CodeAnalysisAlias.SuppressMessage("Design", "CA1001")]
            public void RunShadowed() {}
        }
    }
}
