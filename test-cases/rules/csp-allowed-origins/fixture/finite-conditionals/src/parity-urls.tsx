import { runtimeId, runtimeUrl } from "./runtime-imports";

export function ParityView({ localUnknown }: { localUnknown: string }) {
  void fetch(`https://a.example/${runtimeId}`);
  void fetch(`/api/${runtimeId}`);
  void fetch(location.hash ? "https://a.example/x" : "https://b.example/y");

  void fetch(`https://unlisted-prefix.example/${runtimeId}`);
  void fetch("https://unlisted-concat.example/" + runtimeId);
  void fetch(location.hash ? "https://evil-fetch.example/x" : localUnknown);
  void fetch(location.hash ? "https://evil-imp.example/x" : runtimeUrl);
  void new WebSocket(location.hash ? "wss://evil-ws.example/s" : localUnknown);
  void new EventSource(location.hash ? "https://evil-es.example/s" : localUnknown);

  return (
    <div>
      <img src={location.hash ? "https://evil-img.example/a.png" : localUnknown} alt="" />
      <link
        rel="stylesheet"
        href={location.hash ? "https://evil-css.example/a.css" : localUnknown}
      />
      <img src="https://a.example/banner.png" alt="" />
    </div>
  );
}
