import { runtimeId } from "./runtime-imports";

export function ParityCleanView() {
  void fetch(`https://a.example/${runtimeId}`);
  void fetch("https://b.example/" + runtimeId);
  void fetch(`/api/${runtimeId}`);
  void fetch(location.hash ? "https://a.example/x" : "https://b.example/y");
  return <script src="https://a.example/app.js" />;
}
