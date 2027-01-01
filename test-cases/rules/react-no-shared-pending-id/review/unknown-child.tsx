import { useRemote } from "remote";
function Card({ pending, row, run }) {
  return <button disabled={pending === row.id} onClick={() => run(row.id)} />;
}
export function List({ rows }) {
  const { pending, run } = useRemote();
  return rows.map((row) => <Card row={row} pending={pending} run={run} />);
}
