import { escaped, labels } from './ids';

export default function Page({ field }: { field: 'before' | 'after' }) {
  return <main>
    <section data-pw="row"><button data-pw="save">Save</button></section>
    <p data-pw={labels[field]}>Field</p>
    <p data-pw={escaped.note}>Note</p>
  </main>;
}
