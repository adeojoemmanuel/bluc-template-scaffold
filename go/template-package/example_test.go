package templatepackage_test

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"time"

	templatepackage "github.com/adeojoemmanuel/bluc-template-scaffold/go/template-package"
)

type Item struct {
	ID   string `json:"id"`
	Name string `json:"name"`
}

// A service handler builds its response with OK; json.Marshal omits the
// empty error field.
func ExampleOK() {
	page := templatepackage.Paginated[string]{Items: []string{"first"}, Total: 1, Page: 1, PerPage: 20}
	body, _ := json.Marshal(templatepackage.OK(page))
	fmt.Println(string(body))
	// Output: {"success":true,"data":{"items":["first"],"total":1,"page":1,"per_page":20}}
}

// A client decodes another service's response and gets the data or the
// service's error message.
func ExampleResponse_Unwrap() {
	var res templatepackage.Response[Item]
	_ = json.Unmarshal([]byte(`{"success":false,"error":"item not found"}`), &res)
	if _, err := res.Unwrap(); err != nil {
		fmt.Println("error:", err)
	}
	// Output: error: item not found
}

// Retry server errors with backoff; return client errors at once with Permanent.
func ExampleDo() {
	responses := []struct {
		status int
		body   string
	}{
		{503, `{"success":false,"error":"service unavailable"}`},
		{200, `{"success":true,"data":{"id":"a1","name":"first"}}`},
	}

	policy := templatepackage.Policy{MaxAttempts: 3, InitialBackoff: time.Millisecond, MaxBackoff: time.Millisecond}
	item, err := templatepackage.Do(context.Background(), policy, func(_ context.Context, attempt int) (Item, error) {
		r := responses[attempt-1] // stands in for an HTTP call
		var res templatepackage.Response[Item]
		if err := json.Unmarshal([]byte(r.body), &res); err != nil {
			return Item{}, templatepackage.Permanent(err)
		}
		item, err := res.Unwrap()
		if err != nil && r.status < 500 {
			return Item{}, templatepackage.Permanent(err)
		}
		return item, err
	})

	var serviceErr *templatepackage.ServiceError
	fmt.Println(item.Name, err, errors.As(err, &serviceErr))
	// Output: first <nil> false
}
