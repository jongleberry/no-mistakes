package billing

import (
	"fmt"
	"net/http"
	"strings"
	"time"
)

func firstHelper() string {
	return fmt.Sprint(http.MethodGet, strings.TrimSpace("a"), time.Second)
}
