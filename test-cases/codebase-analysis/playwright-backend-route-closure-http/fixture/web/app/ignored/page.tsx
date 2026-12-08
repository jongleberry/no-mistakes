import { getIgnored } from "../../http/ignored";

export default async function IgnoredPage() {
  const title = await getIgnored();
  return <h1>{title}</h1>;
}
