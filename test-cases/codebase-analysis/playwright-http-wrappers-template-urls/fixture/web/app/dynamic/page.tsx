import { getDynamic } from "../../http/dynamic";

export default async function DynamicPage() {
  await getDynamic("https://api.example.test", "1");
  return <main>Dynamic</main>;
}
