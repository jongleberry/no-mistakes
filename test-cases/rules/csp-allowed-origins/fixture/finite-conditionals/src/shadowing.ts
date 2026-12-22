const endpoint = location.hash ? "https://a.example" : "https://b.example";

export function usesModuleConst() {
  void fetch(endpoint);
}

export function shadowedByParam(endpoint: string) {
  void fetch(endpoint);
}

export function shadowedByLocal(getUrl: () => string) {
  const endpoint = getUrl();
  void fetch(endpoint);
}

export function shadowedByDisallowedConst() {
  const endpoint = location.hash ? "https://a.example" : "https://evil.example";
  void fetch(endpoint);
}

export function shadowedByLet() {
  let endpoint = location.hash ? "https://a.example" : "https://b.example";
  void fetch(endpoint);
}
