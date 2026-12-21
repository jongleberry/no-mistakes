using static App.StaticA;
using static App.StaticB;
using App.NsOne;
using App.NsTwo;

namespace App {
    public static class StaticA {
        public static void Shared() {}
    }

    public static class StaticB {
        public static void Shared() {}
        public static void OnlyB() {}
    }

    namespace NsOne {
        public class DupType {
            public static void Ping() {}
        }
    }

    namespace NsTwo {
        public class DupType {
            public static void Ping() {}
        }
    }

    public class StaticAmbiguityCaller {
        public void CallStaticAmbiguous() {
            Shared();
            OnlyB();
        }

        public void CallTypeAmbiguous() {
            DupType.Ping();
            _ = new DupType();
        }
    }
}
