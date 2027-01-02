function rename(project: { name: string }, name: string) {
  return { ...project, name };
}
export const project = rename({ name: 'desktop' }, 'obsolete');
const original = { name: 'desktop' };
original.name = 'obsolete';
export const alias = original;
export const stable = { name: 'desktop' };
export default rename({ name: 'desktop' }, 'obsolete');
