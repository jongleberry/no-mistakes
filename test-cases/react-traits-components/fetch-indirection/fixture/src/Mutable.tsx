let collect = () => fetch("/mint");
collect = () => Promise.resolve(new Response());

export function Garden() {
  collect();
  return <i />;
}

function sample(value = fetch("/sample")) {
  return value;
}

export function Missing() {
  sample();
  return <i />;
}

export function Uncertain({ values }) {
  sample(...values);
  sample(values[0]);
  return <i />;
}
