const apiHost = location.hash ? "https://a.example" : "https://c.example";

export function loadApi() {
  void fetch(apiHost);
  void fetch(`${apiHost}/v1/items`);
}

export function Banner() {
  return <img src="https://a.example/banner.png" alt="" />;
}
