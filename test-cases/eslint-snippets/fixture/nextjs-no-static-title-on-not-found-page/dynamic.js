import { notFound as missing } from "next/navigation";
export async function generateMetadata() {
  return {};
}
export default function Screen() {
  if (!visible) missing();
  return null;
}
