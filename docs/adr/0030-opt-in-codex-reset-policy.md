# 0030 - Opt-in automatic Codex resets

## Status

Accepted

## Context

[ADR 0013](0013-automatic-codex-banked-resets.md) enabled automatic redemption by default.
A Codex account can exhaust its 5-hour window while its weekly quota still has room. Once
the pool is blocked, that default can spend multiple reset credits in one day.

## Decision

Default to manual redemption. Operators can opt in with `auto_codex_resets` in TOML or
its environment override `UNDERCLASS_AUTO_CODEX_RESETS`:

- `manual` or legacy `false`: never redeem automatically.
- `weekly`: require a verified exhausted 7-day account window.
- `5h`: require a verified exhausted 5-hour account window.
- `any` or legacy `true`: accept any verified exhausted account window.

Use the duration upstream reports, not the position of the window in the response. When
the selected duration or its future reset time is missing, that window cannot qualify.
An unrecognized policy disables automatic redemption.

Keep ADR 0013's live-request trigger, pool-wide availability check, ranking by latest
natural recovery across all exhausted windows, and idempotency rules. The configured
window determines eligibility. Upstream decides which windows a credit resets.
[Manual redemption](0020-manual-codex-reset-redemption.md) does not depend on the automatic policy.

## Consequences

- Deployments without an explicit policy now keep their credits banked. An exhausted pool
  returns its normal quota error when it cannot serve a request.
- Existing deployments with an explicit boolean keep their configured behavior.
- Operators can preserve credits during 5-hour-only outages while still using automatic
  redemption for exhausted weekly windows.
