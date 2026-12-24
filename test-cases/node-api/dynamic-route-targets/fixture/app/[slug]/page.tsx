export default function Page() {
  return <a onClick={() => fetch("/api/orders")}>Order</a>;
}
