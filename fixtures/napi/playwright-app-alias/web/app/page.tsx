import { load } from "@/lib/load";
export default async function Page() { return (await load()).text(); }
