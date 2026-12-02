package main

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"strings"

	"github.com/blueberrycongee/wuu/internal/providers"
)

type object = map[string]any

// The daemon, external agents and native Wuu advertise one tool contract.
type workspaceTools struct{ definitions []providers.ToolDefinition }

func loadTools() (workspaceTools, error) {
	executable, err := os.Executable()
	if err != nil {
		return workspaceTools{}, err
	}
	data, err := os.ReadFile(env("PERSONAL_TOOL_SCHEMA", filepath.Join(filepath.Dir(executable), "tools.json")))
	if err != nil {
		return workspaceTools{}, err
	}
	var definitions []providers.ToolDefinition
	if err = json.Unmarshal(data, &definitions); err != nil {
		return workspaceTools{}, err
	}
	if len(definitions) == 0 {
		return workspaceTools{}, errors.New("empty workspace tool schema")
	}
	return workspaceTools{definitions: definitions}, nil
}
func (w workspaceTools) Definitions() []providers.ToolDefinition { return w.definitions }

func (workspaceTools) Execute(ctx context.Context, call providers.ToolCall) (string, error) {
	var args object
	if err := json.Unmarshal([]byte(call.Arguments), &args); err != nil {
		return "", err
	}
	return workspaceCall(ctx, call.Name, args)
}
func workspaceCall(ctx context.Context, method string, args object) (string, error) {
	body, err := json.Marshal(object{"method": method, "args": args})
	if err != nil {
		return "", err
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, os.Getenv("PERSONAL_ENDPOINT"), bytes.NewReader(body))
	if err != nil {
		return "", err
	}
	req.Header.Set("Authorization", "Bearer "+os.Getenv("PERSONAL_ENGINE_TOKEN"))
	req.Header.Set("Content-Type", "application/json")
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		return "", err
	}
	defer resp.Body.Close()
	if resp.StatusCode != 200 {
		return "", fmt.Errorf("workspace service returned HTTP %d", resp.StatusCode)
	}
	var result struct {
		Result json.RawMessage
		Error  string
	}
	if err = json.NewDecoder(io.LimitReader(resp.Body, 8<<20)).Decode(&result); err != nil {
		return "", err
	}
	if result.Error != "" {
		return "", fmt.Errorf("workspace: %s", result.Error)
	}
	if len(result.Result) == 0 {
		return "", fmt.Errorf("workspace result is missing")
	}
	return strings.TrimSpace(string(result.Result)), nil
}
