// Package migrations embeds the SQL migrations into the binary. They run at
// startup unless DATABASE_RUN_MIGRATIONS=false.
package migrations

import "embed"

// FS holds every *.sql file in this directory.
//
//go:embed *.sql
var FS embed.FS
