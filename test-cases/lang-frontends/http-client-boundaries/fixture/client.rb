Faraday.get("/users?name=O'Reilly")
Faraday.get '/teams?name="operations"'
Net::HTTP.get(URI("http://localhost/exports?name=O'Reilly"))
Net::HTTP.get(URI("http://localhost/ignored?name=O'Reilly") + suffix)
Faraday.get("/escaped-ruby?pattern=\"quoted\"")
Faraday.get '/escaped-bare?pattern=\d+'
Net::HTTP.get(URI("http://localhost/escaped-net?pattern=\d+"))
