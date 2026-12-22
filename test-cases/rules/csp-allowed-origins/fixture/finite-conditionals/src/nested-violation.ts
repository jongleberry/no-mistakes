const region = location.hash ? "us" : location.search ? "eu" : "bad";
const base = `https://${region}.api.example`;

export function request() {
  void fetch(`${base}/v1`);
}
