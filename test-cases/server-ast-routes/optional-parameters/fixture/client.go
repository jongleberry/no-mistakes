package profiles

import "net/http"

func LoadProfiles() (*http.Response, error) {
	return http.Get("http://localhost:3000/api/team/profiles")
}
