function rename(project: { name: string }, name: string) {
  return { ...project, name };
}
const project = rename({ name: 'desktop' }, 'obsolete');
const alias = project;
export default { testDir: './spec', projects: [alias] };
