import { useRemote } from "remote";
function useWrapper() {
  return { pending: useRemote().pending, run: useRemote().run };
}
export function List({ rows }) {
  const { pending, run } = useWrapper();
  return rows.map((row) => <button disabled={pending === row.id} onClick={() => run(row.id)} />);
}
