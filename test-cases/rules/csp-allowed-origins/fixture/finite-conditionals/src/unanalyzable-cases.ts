export function checkUnanalyzable(
  c1: boolean,
  c2: boolean,
  c3: boolean,
  c4: boolean,
  c5: boolean,
  runtimeUrl: string,
  suffix: string,
) {
  let mutableUrl = c1 ? "https://a.example" : "https://b.example";
  void fetch(mutableUrl);

  const partial = c1 ? "https://a.example" : runtimeUrl;
  void fetch(partial);

  const p1 = c1 ? "a" : "b";
  const p2 = c2 ? "c" : "d";
  const p3 = c3 ? "e" : "f";
  const p4 = c4 ? "g" : "h";
  const p5 = c5 ? "i" : "j";
  const tooMany = `https://${p1}${p2}${p3}${p4}${p5}.example`;
  void fetch(tooMany);

  const endpoint = c1 ? "https://a.example" : "https://b.example";
  void fetch(`${endpoint}${suffix}`);
}
