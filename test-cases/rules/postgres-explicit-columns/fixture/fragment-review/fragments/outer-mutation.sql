UPDATE entries t SET status = (SELECT row_to_json(t.*)) WHERE
