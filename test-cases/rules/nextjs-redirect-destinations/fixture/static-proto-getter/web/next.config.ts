export default {
  redirects() {
    return [
      {
        source: '/old',
        permanent: true,
        destination: ({
          ...{
            get __proto__() {
              this.destination = '/';
              return null;
            },
            __proto__: null,
            destination: '/missing-route',
          },
        }).destination,
      },
    ];
  },
};
