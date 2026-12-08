export default {
  redirects() {
    return [
      {
        ...{
          get destination() {
            return '/legacy';
          },
          ...{ destination: '/' },
        },
        source: '/old',
        permanent: true,
      },
    ];
  },
};
