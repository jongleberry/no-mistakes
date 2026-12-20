namespace Alpha
{
    using Attr = Xunit.FactAttribute;
    using SkipAttr = NUnit.Framework.IgnoreAttribute;
    using RetryAttr = NUnit.Framework.RetryAttribute;

    public class AlphaSuite
    {
        [Attr]
        public void FirstDuplicate()
        {
            var value = 1 + 1;
            Assert.Equal(2, value);
        }

        [Attr]
        public void SecondDuplicate()
        {
            var value = 1 + 1;
            Assert.Equal(2, value);
        }

        [Attr]
        [SkipAttr("temporarily disabled")]
        public void SkippedInAlpha()
        {
            Assert.True(true);
        }

        [Attr]
        [RetryAttr(3)]
        public void RetriedInAlpha()
        {
            Assert.True(true);
        }
    }
}

namespace Beta
{
    using Attr = Custom.NotATestAttribute;
    using SkipAttr = Custom.NotAnIgnoreAttribute;
    using RetryAttr = Custom.NotARetryAttribute;

    public class BetaHelper
    {
        [Attr]
        public void NotATestOne()
        {
            var value = 1 + 1;
            Assert.Equal(2, value);
        }

        [Attr]
        public void NotATestTwo()
        {
            var value = 1 + 1;
            Assert.Equal(2, value);
        }

        [Attr]
        [SkipAttr("custom metadata")]
        public void NotASkipInBeta()
        {
            Assert.True(true);
        }

        [Attr]
        [RetryAttr(3)]
        public void NotARetryInBeta()
        {
            Assert.True(true);
        }
    }
}
