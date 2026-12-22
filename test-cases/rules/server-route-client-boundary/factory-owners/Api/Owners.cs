namespace Api {
    class Parent { protected HttpClient inherited; }
    class Handler : Parent {
        HttpClient client;
        static HttpClient shared;
        void Run(Handler other, Local.Handler local, string url) {
            client.GetAsync(url);
            other.client.GetAsync(url);
            inherited.GetAsync(url);
            Api.Handler.shared.GetAsync(url);
            local.client.GetAsync(url);
        }
    }
    class Outer {
        class Parent { protected HttpClient inherited; }
        class Handler : Parent {
            HttpClient client;
            void Run(Handler other, string url) {
                other.client.GetAsync(url);
                base.inherited.GetAsync(url);
            }
        }
    }
    class Other {
        class Parent { protected Cache inherited; }
        class Handler : Parent {
            Cache client;
            void Run(Handler other, string key) {
                other.client.GetAsync(key);
                base.inherited.GetAsync(key);
            }
        }
    }
}
namespace Local {
    class Parent { protected Cache inherited; }
    class Handler : Parent {
        public Cache client;
        static Cache shared;
        void Run(Handler other, string key) {
            client.GetAsync(key);
            other.client.GetAsync(key);
            inherited.GetAsync(key);
            Local.Handler.shared.GetAsync(key);
        }
    }
}
