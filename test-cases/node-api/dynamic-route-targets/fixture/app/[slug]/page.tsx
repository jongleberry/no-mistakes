export default function Page() {
  void fetch("/api/orders");
  return <a>Order</a>;
}
