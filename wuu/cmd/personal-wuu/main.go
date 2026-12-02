// Command personal-wuu embeds the Wuu tool loop and Personal identity/prompt policy.
package main

import (
	"bufio"
	"bytes"
	"context"
	_ "embed"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"time"

	"github.com/blueberrycongee/wuu/internal/agent"
	"github.com/blueberrycongee/wuu/internal/authstorage"
	"github.com/blueberrycongee/wuu/internal/credentialstore"
	"github.com/blueberrycongee/wuu/internal/providers"
	"github.com/blueberrycongee/wuu/internal/providers/codex"
)

//go:embed personal.inc.mjs
var personalSource string

//go:embed host.inc.mjs
var hostSource string

type command struct {
	ID      string
	Type    string
	Message string
}
type runtime struct {
	dir, session, name, duty, model string
	runner                          *agent.StreamRunner
	outputMu                        sync.Mutex
}

func env(key, fallback string) string {
	if s := os.Getenv(key); s != "" {
		return s
	}
	return fallback
}
func (r *runtime) emit(v object) {
	r.outputMu.Lock()
	defer r.outputMu.Unlock()
	_ = json.NewEncoder(os.Stdout).Encode(v)
}
func (r *runtime) response(c command, err error, data object) {
	v := object{"type": "response", "id": c.ID, "command": c.Type, "success": err == nil}
	if err != nil {
		v["error"] = err.Error()
	} else {
		v["data"] = data
	}
	r.emit(v)
}
func (r *runtime) prompt(ctx context.Context) (string, error) {
	state, err := workspaceCall(ctx, "context", object{})
	if err != nil {
		return "", err
	}
	var dynamic struct {
		Name string
		Duty string
	}
	if err = json.Unmarshal([]byte(state), &dynamic); err != nil {
		return "", err
	}
	if dynamic.Name == "" {
		dynamic.Name = r.name
	}
	if dynamic.Duty == "" {
		dynamic.Duty = r.duty
	}
	input, err := json.Marshal(object{"name": dynamic.Name, "duty": dynamic.Duty, "model": r.model, "context": json.RawMessage(state)})
	if err != nil {
		return "", err
	}
	child := exec.CommandContext(ctx, env("PERSONAL_NODE", "node"), "--input-type=module", "-e", personalSource+hostSource)
	child.Stdin = bytes.NewReader(input)
	var diagnostic bytes.Buffer
	child.Stderr = &diagnostic
	out, err := child.Output()
	if err != nil {
		return "", fmt.Errorf("Personal identity/prompt: %w: %s", err, strings.TrimSpace(diagnostic.String()))
	}
	return string(out), nil
}
func (r *runtime) historyPath() string { return filepath.Join(r.dir, "history-"+r.session+".json") }
func (r *runtime) readHistory() ([]providers.ChatMessage, error) {
	data, err := os.ReadFile(r.historyPath())
	if errors.Is(err, os.ErrNotExist) {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}
	var history []providers.ChatMessage
	err = json.Unmarshal(data, &history)
	return history, err
}
func (r *runtime) writeHistory(history []providers.ChatMessage) error {
	data, err := json.Marshal(history)
	if err != nil {
		return err
	}
	file, err := os.CreateTemp(r.dir, ".turn-")
	if err != nil {
		return err
	}
	defer os.Remove(file.Name())
	_, err = file.Write(data)
	if err == nil {
		err = file.Sync()
	}
	closeErr := file.Close()
	if err != nil {
		return err
	}
	if closeErr != nil {
		return closeErr
	}
	return os.Rename(file.Name(), r.historyPath())
}
func (r *runtime) run(ctx context.Context, c command) (string, error) {
	system, err := r.prompt(ctx)
	if err != nil {
		return "", err
	}
	history, err := r.readHistory()
	if err != nil {
		return "", err
	}
	history = append(history, providers.ChatMessage{Role: "user", Content: c.Message})
	if err = r.writeHistory(history); err != nil {
		return "", err
	}
	input := append([]providers.ChatMessage{{Role: "system", Content: system}}, history...)
	res, turnErr := r.runner.RunWithCallback(ctx, input, func(e providers.StreamEvent) {
		switch e.Type {
		case providers.EventContentDelta:
			r.emit(object{"type": "message_update", "assistantMessageEvent": object{"type": "text_delta", "delta": e.Content}})
		case providers.EventToolUseStart:
			if e.ToolCall != nil {
				r.emit(object{"type": "tool_execution_start", "toolName": e.ToolCall.Name})
			}
		}
	})
	if res.HistoryRewritten {
		history = nil
	}
	for _, msg := range res.NewMessages {
		if msg.Role != "system" {
			history = append(history, msg)
		}
	}
	if err = r.writeHistory(history); err != nil {
		return res.Content, errors.Join(turnErr, err)
	}
	return res.Content, turnErr
}
func newRuntime() (*runtime, error) {
	r := &runtime{dir: os.Getenv("PERSONAL_AGENT_DIR"), session: os.Getenv("PERSONAL_AGENT_SESSION"), name: env("PERSONAL_AGENT_NAME", "小满"), duty: os.Getenv("PERSONAL_AGENT_DUTY"), model: env("PERSONAL_WUU_MODEL", "gpt-6.1-terra")}
	if r.dir == "" || !filepath.IsLocal(r.session) || filepath.Base(r.session) != r.session || os.Getenv("PERSONAL_AGENT_ID") == "" {
		return nil, fmt.Errorf("workspace did not provide Agent directory, identity and session")
	}
	if err := os.MkdirAll(r.dir, 0700); err != nil {
		return nil, err
	}
	home, err := os.UserHomeDir()
	if err != nil {
		return nil, err
	}
	credentials, err := authstorage.NewNativeStore(credentialstore.NewFileStore(filepath.Join(r.dir, "credentials.json")), r.dir, home)
	if err != nil {
		return nil, err
	}
	client, err := codex.New(codex.ClientConfig{Credentials: credentials, ReuseCodexCredentials: true})
	if err != nil {
		return nil, err
	}
	tools, err := loadTools()
	if err != nil {
		return nil, fmt.Errorf("load tool definitions: %w", err)
	}
	r.runner = &agent.StreamRunner{LoopDriver: agent.DefaultDriver{}, Client: client, ProviderName: "openai-codex", Model: r.model, Tools: tools, PromptCacheKey: r.session, MaxSteps: 32}
	return r, nil
}
func main() {
	r, err := newRuntime()
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	var mu sync.Mutex
	var cancel context.CancelFunc
	var turns sync.WaitGroup
	scan := bufio.NewScanner(os.Stdin)
	scan.Buffer(make([]byte, 4096), 16<<20)
	for scan.Scan() {
		var c command
		if err := json.Unmarshal(scan.Bytes(), &c); err != nil {
			r.response(c, err, nil)
			continue
		}
		switch c.Type {
		case "get_state":
			r.response(c, nil, object{"model": object{"provider": "Wuu / openai-codex", "id": r.model}})
		case "prompt":
			mu.Lock()
			if cancel != nil {
				mu.Unlock()
				r.response(c, errors.New("Agent is busy"), nil)
				continue
			}
			ctx, stop := context.WithTimeout(context.Background(), 20*time.Minute)
			cancel = stop
			mu.Unlock()
			r.response(c, nil, object{"disposition": "started"})
			r.emit(object{"type": "message_start", "message": object{"role": "assistant"}})
			turns.Add(1)
			go func(c command) {
				defer turns.Done()
				txt, err := r.run(ctx, c)
				msg := object{"role": "assistant", "content": txt}
				if err != nil {
					msg["errorMessage"] = err.Error()
				}
				r.emit(object{"type": "message_end", "message": msg})
				mu.Lock()
				aborted := ctx.Err() != nil
				stop()
				cancel = nil
				r.emit(object{"type": "agent_settled", "aborted": aborted})
				mu.Unlock()
			}(c)
		case "abort":
			mu.Lock()
			if cancel != nil {
				cancel()
			}
			mu.Unlock()
			r.response(c, nil, nil)
		case "clear_queue":
			r.response(c, nil, nil)
		default:
			r.response(c, fmt.Errorf("unsupported command %q", c.Type), nil)
		}
	}
	mu.Lock()
	if cancel != nil {
		cancel()
	}
	mu.Unlock()
	turns.Wait()
}
