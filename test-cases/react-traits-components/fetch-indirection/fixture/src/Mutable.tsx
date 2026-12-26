let collect = () => fetch("/mint");
collect = () => Promise.resolve(new Response());

export function Garden() {
  collect();
  return <i />;
}
