export async function loader({ request }: { request: Request }) {
  const url = new URL(request.url);
  return { page: url.searchParams.get("page") };
}

export default function Dual() {
  return null;
}
