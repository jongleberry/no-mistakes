for (const section of ["posts"]) app.route(`/${section}/:id.md`).get(render);
