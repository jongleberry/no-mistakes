Faraday.get("/users?name=O'Reilly")
Faraday.get '/teams?name="operations"'
Net::HTTP.get(URI("http://localhost/exports?name=O'Reilly"))
Net::HTTP.get(URI("http://localhost/ignored?name=O'Reilly") + suffix)
