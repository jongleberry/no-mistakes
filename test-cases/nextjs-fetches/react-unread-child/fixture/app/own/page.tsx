import { Broken } from "../../ui/Broken";

export default async function OwnPage() {
  await fetch("/api/own");
  return <Broken />;
}
