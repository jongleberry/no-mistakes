export default {
  redirects() {
    return [
      {
        ...{
          get label() {
            this.destination = '/missing-route';
            return 'legacy';
          },
          set label(value) {},
          destination: '/',
        },
      },
    ];
  },
};
