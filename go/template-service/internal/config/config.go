// Package config reads and validates every setting the service uses.
//
// Values come from the environment or a .env file (the real environment
// wins). Variable names match the Rust and Node.js templates, so all three
// run under the same deployment config. Service-specific variables use the
// TEMPLATE_SERVICE_ prefix.
package config

import (
	"fmt"
	"log/slog"
	"regexp"
	"strconv"
	"strings"
	"time"
)

// Config is the validated configuration.
type Config struct {
	HTTP     HTTPConfig
	APIKey   string
	Database DatabaseConfig
	// Kafka is nil when KAFKA_BROKERS is unset: events are then logged.
	Kafka          *KafkaConfig
	Log            LogConfig
	MetricsEnabled bool
	ShutdownDrain  time.Duration
	ShutdownWait   time.Duration
	WorkerInterval time.Duration
}

type HTTPConfig struct {
	Port           int
	RequestTimeout time.Duration
}

type DatabaseConfig struct {
	URL           string
	Schema        string
	MaxConns      int32
	RunMigrations bool
}

type KafkaConfig struct {
	Brokers       []string
	ClientID      string
	GroupID       string
	ConsumeTopics []string
	DLQSuffix     string
	TLS           bool
	// SASL is nil unless KAFKA_SECURITY_PROTOCOL is sasl_plaintext or sasl_ssl.
	SASL *SASLConfig
}

type SASLConfig struct {
	Mechanism string // PLAIN, SCRAM-SHA-256 or SCRAM-SHA-512
	Username  string
	Password  string
}

type LogConfig struct {
	Level slog.Level
	JSON  bool
}

var schemaName = regexp.MustCompile(`^[a-z_][a-z0-9_]*$`)

// Load parses and validates the environment. `getenv` is os.Getenv in main
// and a map lookup in tests. The returned error lists every problem.
func Load(getenv func(string) string) (*Config, error) {
	p := parser{getenv: getenv}

	cfg := &Config{
		APIKey: p.required("SERVICE_API_KEY"),
		Database: DatabaseConfig{
			URL:           p.required("DATABASE_URL"),
			Schema:        p.str("DATABASE_SCHEMA", "template_service"),
			MaxConns:      p.maxConns(),
			RunMigrations: p.boolean("DATABASE_RUN_MIGRATIONS", true),
		},
		HTTP: HTTPConfig{
			Port:           p.port(),
			RequestTimeout: p.seconds("HTTP_REQUEST_TIMEOUT_SECS", 30),
		},
		Log: LogConfig{
			Level: p.logLevel("LOG_LEVEL", slog.LevelInfo),
			JSON:  p.oneOf("LOG_FORMAT", "text", "text", "json") == "json",
		},
		MetricsEnabled: p.boolean("METRICS_ENABLED", true),
		ShutdownDrain:  p.secondsAllowZero("SHUTDOWN_DRAIN_SECS", 0),
		ShutdownWait:   p.seconds("SHUTDOWN_TIMEOUT_SECS", 20),
		WorkerInterval: p.seconds("TEMPLATE_SERVICE_WORKER_INTERVAL_SECS", 30),
	}

	if s := cfg.Database.Schema; s != "" && !schemaName.MatchString(s) {
		p.fail("DATABASE_SCHEMA", "must be a lowercase identifier")
	}

	if brokers := p.list("KAFKA_BROKERS"); len(brokers) > 0 {
		protocol := p.oneOf("KAFKA_SECURITY_PROTOCOL", "plaintext", "plaintext", "ssl", "sasl_plaintext", "sasl_ssl")
		k := &KafkaConfig{
			Brokers:       brokers,
			ClientID:      p.str("KAFKA_CLIENT_ID", "template-service"),
			GroupID:       p.str("KAFKA_GROUP_ID", "template-service"),
			ConsumeTopics: p.list("TEMPLATE_SERVICE_CONSUME_TOPICS"),
			DLQSuffix:     p.str("KAFKA_DLQ_SUFFIX", ".dlq"),
			TLS:           protocol == "ssl" || protocol == "sasl_ssl",
		}
		if strings.HasPrefix(protocol, "sasl") {
			k.SASL = &SASLConfig{
				Mechanism: p.oneOf("KAFKA_SASL_MECHANISM", "SCRAM-SHA-512", "PLAIN", "SCRAM-SHA-256", "SCRAM-SHA-512"),
				Username:  p.required("KAFKA_SASL_USERNAME"),
				Password:  p.required("KAFKA_SASL_PASSWORD"),
			}
		}
		cfg.Kafka = k
	}

	if len(p.problems) > 0 {
		return nil, fmt.Errorf("invalid configuration:\n  %s", strings.Join(p.problems, "\n  "))
	}
	return cfg, nil
}

// parser collects every problem instead of stopping at the first.
type parser struct {
	getenv   func(string) string
	problems []string
}

func (p *parser) fail(key, msg string) { p.problems = append(p.problems, key+": "+msg) }

func (p *parser) get(key string) string { return strings.TrimSpace(p.getenv(key)) }

func (p *parser) str(key, def string) string {
	if v := p.get(key); v != "" {
		return v
	}
	return def
}

func (p *parser) required(key string) string {
	v := p.get(key)
	if v == "" {
		p.fail(key, "is required")
	}
	return v
}

func (p *parser) list(key string) []string {
	var out []string
	for _, s := range strings.Split(p.get(key), ",") {
		if s = strings.TrimSpace(s); s != "" {
			out = append(out, s)
		}
	}
	return out
}

func (p *parser) int(key string, def int, min int) int {
	v := p.get(key)
	if v == "" {
		return def
	}
	n, err := strconv.Atoi(v)
	if err != nil || n < min {
		p.fail(key, fmt.Sprintf("must be an integer >= %d, got %q", min, v))
		return def
	}
	return n
}

func (p *parser) positiveInt(key string, def int) int { return p.int(key, def, 1) }

func (p *parser) seconds(key string, def int) time.Duration {
	return time.Duration(p.int(key, def, 1)) * time.Second
}

func (p *parser) secondsAllowZero(key string, def int) time.Duration {
	return time.Duration(p.int(key, def, 0)) * time.Second
}

func (p *parser) boolean(key string, def bool) bool {
	switch strings.ToLower(p.get(key)) {
	case "":
		return def
	case "true", "1":
		return true
	case "false", "0":
		return false
	default:
		p.fail(key, "must be true or false")
		return def
	}
}

func (p *parser) oneOf(key, def string, allowed ...string) string {
	v := p.str(key, def)
	for _, a := range allowed {
		if strings.EqualFold(v, a) {
			return a
		}
	}
	p.fail(key, fmt.Sprintf("must be one of %s, got %q", strings.Join(allowed, ", "), v))
	return def
}

func (p *parser) logLevel(key string, def slog.Level) slog.Level {
	v := p.get(key)
	if v == "" {
		return def
	}
	var level slog.Level
	if err := level.UnmarshalText([]byte(v)); err != nil {
		p.fail(key, "must be debug, info, warn or error")
		return def
	}
	return level
}

// maxConns reads DATABASE_MAX_CONNECTIONS (1-1000, default 10).
func (p *parser) maxConns() int32 {
	n := p.positiveInt("DATABASE_MAX_CONNECTIONS", 10)
	if n > 1000 {
		p.fail("DATABASE_MAX_CONNECTIONS", "must be at most 1000")
		return 10
	}
	return int32(n) //nolint:gosec // G115: bounded to 1000 above
}

// port reads TEMPLATE_SERVICE_PORT, then HTTP_PORT, then PORT; default 8080.
func (p *parser) port() int {
	for _, key := range []string{"TEMPLATE_SERVICE_PORT", "HTTP_PORT", "PORT"} {
		if p.get(key) != "" {
			n := p.positiveInt(key, 8080)
			if n > 65535 {
				p.fail(key, "must be at most 65535")
			}
			return n
		}
	}
	return 8080
}
