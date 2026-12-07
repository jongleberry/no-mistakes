const base = { destination: '/missing-route' };
export default {
  redirects() {
    return [{ ...base, get destination() { return '/'; } }];
  },
};
