import { actions, escaped, labels } from './ids';

export default function Page({ field }: { field: 'before' | 'after' }) {
  const ids = { save: 'draft', set tag(value: string) { this.save = value; } };
  const { save } = ids;
  return <main>
    <section data-pw="row"><button data-pw="save">Save</button></section>
    <p data-pw={labels[field]}>Field</p>
    <p data-pw={escaped.note}>Note</p>
    <p data-pw={ids.save}>Local</p>
    <p data-pw={save}>Destructured</p>
    <p data-pw={actions.save}>Imported</p>
  </main>;
}
