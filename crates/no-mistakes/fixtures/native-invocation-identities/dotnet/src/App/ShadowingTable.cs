using System;
using System.Collections.Generic;
using System.Linq;

namespace Demo.App
{
    public class CSharpShadowingTable
    {
        private readonly Demo.Safe.Client api = new Demo.Safe.Client();

        private bool TryGet(out object? value) { value = null; return false; }
        private (object, object) GetPair() => (new object(), new object());

        public void ShadowSingleParamLambda()
        {
            Action<object> f = api => api.Send();
        }

        public void ShadowTypedLambda()
        {
            Action<object> f = (object api) => api.Send();
        }

        public void ShadowAnonDelegate()
        {
            Action<object> f = delegate(object api) { api.Send(); };
        }

        public void ShadowIsPattern(object x)
        {
            if (x is object api)
            {
                api.Send();
            }
        }

        public void ShadowVarPattern(object x)
        {
            if (x is var api)
            {
                api.Send();
            }
        }

        public int ShadowSwitchPattern(object x)
        {
            return x switch
            {
                object api => api.Send().GetHashCode(),
                _ => 0,
            };
        }

        public void ShadowOutVar()
        {
            if (TryGet(out var api))
            {
                api.Send();
            }
        }

        public void ShadowCatch()
        {
            try {}
            catch (Exception api)
            {
                api.Send();
            }
        }

        public void ShadowDeconstruct()
        {
            var (api, other) = GetPair();
            api.Send();
        }

        public void ShadowForeachDeconstruct(List<(object, object)> pairs)
        {
            foreach (var (api, other) in pairs)
            {
                api.Send();
            }
        }

        public void ShadowLinqFrom(IEnumerable<object> items)
        {
            var q = from api in items select api.Send();
        }

        public void ShadowLinqLet(IEnumerable<object> items)
        {
            var q = from item in items let api = item select api.Send();
        }

        public void ShadowLinqJoin(IEnumerable<object> items)
        {
            var q = from item in items join api in items on item equals api select api.Send();
        }

        public void ShadowLocalVar(object other)
        {
            var api = other;
            api.Send();
        }

        public void ShadowParam(object api)
        {
            api.Send();
        }
    }
}
