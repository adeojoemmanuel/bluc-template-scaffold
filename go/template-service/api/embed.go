// Package api embeds the OpenAPI document and the Swagger UI page.
package api

import _ "embed"

// OpenAPI is the API description served at /openapi.yaml. Keep it in step
// with the routes: TestOpenAPIListsEveryRoute fails when they drift.
//
//go:embed openapi.yaml
var OpenAPI []byte

// SwaggerUI is the page served at /swagger-ui. It loads Swagger UI from a CDN.
//
//go:embed swagger-ui.html
var SwaggerUI []byte
