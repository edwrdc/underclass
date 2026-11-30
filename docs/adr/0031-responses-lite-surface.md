# 0031 - Responses Lite surface

## Status

Accepted

## Context

The Codex backend has an internal request mode, Responses Lite, selected by the
`x-openai-internal-codex-responses-lite` header. The official Codex client uses it for current
GPT models, and Pi's Codex Conversion extension can send it through a Responses proxy. A Lite
body has a different layout from a plain Responses body: tools are namespaced, and only
function tools, custom tools and client-side tool search are accepted.

Underclass already copies the header to Codex. But the pool is flat (ADR 0010), so a Lite
request for a model that Copilot also lists could be routed to a Copilot account. Copilot does
not understand the Lite layout. The proxy cannot rebuild a plain body from a Lite body, because
only the client knows the original tool and message structure.

## Decision

- Add `Surface::ResponsesLite`. An OpenAI-shaped request carrying the Lite header routes on this
  surface; everything else stays on `Surface::OpenAI`.
- Codex declares both `OpenAI` and `ResponsesLite`. Copilot declares only `OpenAI`.
- Selection, sticky bindings, per-surface saturation and the unknown-model fallback follow
  ADR 0024 without changes. When no Codex account can serve a Lite request, the client gets the
  usual saturation `429`. The proxy does not downgrade the request.
- Falling back to plain Responses is the client's job: it turns Lite off and sends a plain
  request, which routes on `Surface::OpenAI` again.

## Consequences

- Lite traffic is limited to Codex accounts. A pool whose Codex accounts are all exhausted
  reports saturation for Lite requests even when Copilot accounts are healthy.
- Clients can use Lite through underclass, and they get Codex-only features that depend on it,
  such as native v2 compaction in Pi's Codex Conversion extension.
- If OpenAI changes or removes Lite, only the Codex backend and this surface are affected.
