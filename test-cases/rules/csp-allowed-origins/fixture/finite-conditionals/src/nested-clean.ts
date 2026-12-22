const region = location.hash ? "us" : location.search ? "eu" : "ap";
const base = `https://${region}.api.example`;

export function request(id: string) {
  void fetch(base);
  void fetch(`${base}/v1/${id}`);
}
