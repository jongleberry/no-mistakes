declare const opts: RequestInit;

export default async function WidgetsPage() {
  await fetch("/api/widgets");
  await fetch("/api/widgets", { method: "post" });
  await fetch("/api/widgets", { ...opts, method: "DELETE" });
  await fetch("/api/widgets", { method: "PUT", ...opts });
  await fetch("/api/widgets", opts);
  return null;
}
