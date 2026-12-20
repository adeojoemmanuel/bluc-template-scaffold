package config

import (
	"log/slog"
	"strings"
	"testing"
	"time"
)

func env(vars map[string]string) func(string) string {
	return func(k string) string { return vars[k] }
}

func required(extra map[string]string) func(string) string {
	vars := map[string]string{"DATABASE_URL": "postgres://u:p@localhost/db", "SERVICE_API_KEY": "k"}
	for k, v := range extra {
		vars[k] = v
	}
	return env(vars)
}

func TestDefaults(t *testing.T) {
	c, err := Load(required(nil))
	if err != nil {
		t.Fatal(err)
	}
	if c.HTTP.Port != 8080 || c.Database.Schema != "template_service" || c.Kafka != nil ||
		!c.MetricsEnabled || c.WorkerInterval != 30*time.Second || c.Log.Level != slog.LevelInfo || !c.Database.RunMigrations {
		t.Fatalf("unexpected defaults: %+v", c)
	}
}

func TestPortPrecedence(t *testing.T) {
	c, _ := Load(required(map[string]string{"PORT": "1", "HTTP_PORT": "2"}))
	if c.HTTP.Port != 2 {
		t.Fatalf("HTTP_PORT should win over PORT, got %d", c.HTTP.Port)
	}
	c, _ = Load(required(map[string]string{"PORT": "1", "HTTP_PORT": "2", "TEMPLATE_SERVICE_PORT": "3"}))
	if c.HTTP.Port != 3 {
		t.Fatalf("TEMPLATE_SERVICE_PORT should win, got %d", c.HTTP.Port)
	}
}

func TestListsEveryProblem(t *testing.T) {
	_, err := Load(env(map[string]string{"METRICS_ENABLED": "maybe", "LOG_FORMAT": "xml"}))
	if err == nil {
		t.Fatal("expected an error")
	}
	for _, want := range []string{"SERVICE_API_KEY", "DATABASE_URL", "METRICS_ENABLED", "LOG_FORMAT"} {
		if !strings.Contains(err.Error(), want) {
			t.Errorf("error should mention %s:\n%s", want, err)
		}
	}
}

func TestKafka(t *testing.T) {
	c, err := Load(required(map[string]string{
		"KAFKA_BROKERS":                   "a:9092, b:9092",
		"TEMPLATE_SERVICE_CONSUME_TOPICS": "t1,t2",
		"KAFKA_SECURITY_PROTOCOL":         "sasl_ssl",
		"KAFKA_SASL_USERNAME":             "user",
		"KAFKA_SASL_PASSWORD":             "pass",
	}))
	if err != nil {
		t.Fatal(err)
	}
	k := c.Kafka
	if len(k.Brokers) != 2 || k.Brokers[1] != "b:9092" || len(k.ConsumeTopics) != 2 || !k.TLS ||
		k.SASL == nil || k.SASL.Mechanism != "SCRAM-SHA-512" || k.SASL.Username != "user" {
		t.Fatalf("unexpected kafka config: %+v %+v", k, k.SASL)
	}
}

func TestSASLNeedsCredentials(t *testing.T) {
	_, err := Load(required(map[string]string{"KAFKA_BROKERS": "a:9092", "KAFKA_SECURITY_PROTOCOL": "sasl_ssl"}))
	if err == nil || !strings.Contains(err.Error(), "KAFKA_SASL_USERNAME") {
		t.Fatalf("expected a SASL credentials error, got %v", err)
	}
}

func TestRejectsUnsafeSchema(t *testing.T) {
	_, err := Load(required(map[string]string{"DATABASE_SCHEMA": `x"; drop`}))
	if err == nil || !strings.Contains(err.Error(), "DATABASE_SCHEMA") {
		t.Fatalf("expected a schema error, got %v", err)
	}
}
