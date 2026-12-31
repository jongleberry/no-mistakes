export default {
  stories: [
    '../*.stories.tsx',
    '../catalog',
    { directory: '../other' },
    { directory: '../generated', files: getFiles() },
    ...getStories(),
  ],
}
