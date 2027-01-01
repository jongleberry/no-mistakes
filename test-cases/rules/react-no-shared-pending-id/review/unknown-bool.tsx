import { useRemote } from "remote";
function Card({ busy, run }) {
  return <button disabled={busy} onClick={run} />;
}
export function List({ rows }) {
  const { pending, run } = useRemote();
  return rows.map((row) => <Card row={row} busy={pending === row.id} run={() => run(row.id)} />);
}
