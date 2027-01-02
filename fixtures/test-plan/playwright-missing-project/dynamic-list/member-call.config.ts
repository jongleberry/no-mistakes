function rename(project: { name: string }, name: string) {
  return { ...project, name };
}
const profiles = { primary: rename({ name: 'desktop' }, 'obsolete') };
export default { testDir: './spec', projects: [profiles.primary] };
