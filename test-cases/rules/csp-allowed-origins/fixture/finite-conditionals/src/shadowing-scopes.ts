const endpoint = location.hash ? "https://a.example" : "https://b.example";
let reassigned = "https://a.example";
reassigned = "https://evil.example";
const bumped = "https://a.example";
bumped++;

export function usesCleanModuleConst() {
  void fetch(endpoint);
}

export function shadowedByScopes(
  items: string[],
  obj: Record<string, string>,
  { a, ...rest }: { a: string; b: string },
  [first, ...more]: string[],
  flag = false,
  ...tail: string[]
) {
  void a;
  void rest;
  void first;
  void more;
  void tail;
  try {
    let endpoint = "https://local.example";
    endpoint = "https://other.example";
    void endpoint;
    for (let endpoint = 0; endpoint < 1; endpoint++) {
      void fetch(String(endpoint));
    }
    for (const endpoint in obj) {
      void fetch(endpoint);
    }
    for (const endpoint of items) {
      void fetch(endpoint);
    }
    switch (flag) {
      case true: {
        const endpoint = items[0];
        void fetch(endpoint);
        break;
      }
    }
  } catch (endpoint) {
    void fetch(String(endpoint));
  }
  if (flag) {
    var hoisted = items[0];
    void hoisted;
  }
  void fetch(reassigned);
  void fetch(bumped);
}

export function shadowedByDecl() {
  function endpoint() {
    return "https://a.example";
  }
  void fetch(endpoint as unknown as string);
}

export function shadowedByClass() {
  class endpoint {}
  void fetch(endpoint as unknown as string);
}

export class Holder {
  static {
    const endpoint = location.href;
    void fetch(endpoint);
  }
}

export namespace Nested {
  const endpoint = location.href;
  void fetch(endpoint);
}
