function rename(project: { name: string }, name: string) {
  return { ...project, name };
}
const project = rename({ name: 'desktop' }, 'obsolete');
export default { testDir: './spec', projects: [{ ...project }] };
