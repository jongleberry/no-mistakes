package order

import "fmt"

func Example_blank() {
	fmt.Println("opal")
	//
	// Output: opal
}

func Example_block() {
	fmt.Println("yes")
	/* */
	// Output: yes
}

func Example_slash() {
	fmt.Println("yes")
	// */
	// Output: yes
}
