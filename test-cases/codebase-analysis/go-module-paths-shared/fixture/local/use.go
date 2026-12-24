package local

import "errors"

func Fail() error {
	return errors.New("failed")
}
