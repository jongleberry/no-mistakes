export default function CardHeader() {
  return <h2>a star export does not pass on this default</h2>;
}

export function CardTitle() {
  return <h3>hidden by the named export of the barrel</h3>;
}
