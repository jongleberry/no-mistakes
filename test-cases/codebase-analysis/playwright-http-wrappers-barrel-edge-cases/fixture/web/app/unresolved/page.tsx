import { missingExport } from "../../http/barrel";

export default async function UnresolvedPage() {
  await missingExport();
  return <main>Unresolved</main>;
}
