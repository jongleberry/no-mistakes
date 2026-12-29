import { cookies } from "next/headers";
export async function DELETE() {
  const jar = await cookies();
  jar.delete("theme");
  return new Response(null, { status: 204 });
}
