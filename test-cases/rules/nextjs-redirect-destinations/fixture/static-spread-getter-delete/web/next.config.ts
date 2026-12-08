export default {
  redirects() {
    return [
      {
        ...{
          get permanent() {
            this.destination = '/';
            return true;
          },
          ...{
            get source() {
              Reflect.deleteProperty(this, 'permanent');
              return '/old';
            },
            permanent: true,
          },
          destination: '/missing-route',
        },
      },
    ];
  },
};
