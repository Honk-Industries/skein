# Providers

## Routes

A route is a file that defines the address, model, provider, billing (`metered`, `subscription`, or `local`), effort, service tier, and, for metered routes, a price with the date on which it was checked. Skein selects a route as a whole, so a model change cannot hide an accompanying billing change.

A route contains three kinds of information. Each kind changes under different conditions:

| Kind | Examples | Change |
|---|---|---|
| Chosen by the user | Model, provider, effort, address, tier, and extra settings | The thread does not continue until the user accepts the change |
| Published by the provider | Price and context size | Skein displays changes before the next request |
| Observed | The price at the time of a request and cached tokens | Never; observations are part of the record |

`skein add` creates a route. For OpenRouter, it looks up providers, prices, and efforts in the public list without a key or a model request. Adding a route does not allow any role to use it. `skein refresh` updates the price and context size without changing anything else in the file.

The setting `request` passes additional parameters to a provider. Parameters that are known to replace Skein's own settings, select another model, or let the provider run tools are rejected. The list cannot be complete. A review bypassed an earlier version with `max_completion_tokens`, a second name for a limit that the list included under its first name.

## Retries

One step sends one request with one exception. Skein retries a local model request after HTTP 429 or 503, and an OpenRouter request after HTTP 503, up to three times after a delay, subject to the provider, delay, turn-limit, and stop conditions in `DESIGN.md`. The retry decision treats every local route as free of charge. OpenRouter HTTP 429 is recorded as an unknown cost and is not retried automatically because the attempt may have been billed. A lost response is never retried automatically because it may have been billed and the model may have completed it.

## ChatGPT subscriptions

Skein uses its own registration with OpenAI's sign-in and never a token that belongs to another program. No price applies to a subscription, so the limits on requests, commands, and time bound its usage.

A program cannot determine whether the purchase of additional credits is disabled in the account. `skein config` asks the user and records the date of the confirmation. A review found that input typed before the question appeared could answer the question. Skein now discards earlier input and accepts only a complete line typed on a terminal while the question is displayed.

## Claude subscriptions

Three ways to use a Claude subscription were examined:

| | The installed `claude` program | API sign-in | Copying the subscription's token |
|---|---|---|---|
| Billing | Subscription | Per request | Subscription |
| Who runs the agent loop | Claude Code | Skein | Skein |
| Exact record of each request | No | Yes | Yes |
| Permitted by Anthropic's terms | Yes, for the unmodified program and the user's own subscription | Yes | No |

Skein uses the first option. It limits the loss of control by removing everything removable from Claude Code. Skein disables the built-in tools and offers only Skein's tools. Claude Code stores no session. Skein supplies the conversation from its journal for each turn, so a thread can continue on another route.

If a subscription has extra usage enabled, the provider bills requests beyond the allowance. Claude Code reports extra usage only after a response has started and thereafter only when the status changes. Skein therefore runs no command in a turn until Claude Code has reported the billing status once. If extra usage is reported, Skein stores a marker that disables every route through Claude Code until the user deletes the marker. The request that reveals extra usage may already have been billed.

Claude's reasoning blocks are bound to the prompt and the tools that preceded them. If the prompt or tools change, Claude permanently rejects a request that contains those blocks. Skein omits the blocks after such a change, but only for Claude because other models may need them.

Skein considered Codex as a similar transport for ChatGPT subscriptions and rejected it. Codex keeps its own command runner and subagents even with all options disabled, and Skein supports these subscriptions directly.

The following have not been observed in practice: renewing a sign-in within the sandbox, reaching the usage limit, and extra usage.

## OpenRouter

OpenRouter provides many models from many providers at one address. By default, OpenRouter selects a provider automatically. Skein configures it as follows:

- Every route names its provider, and fallbacks to other providers and models are disabled.
- Truncating long conversations is disabled.
- OpenRouter silently substitutes the nearest effort if a model does not support the requested one. A route therefore lists the supported efforts, and Skein rejects unsupported efforts.
- Requests carry Skein's name so that the user can identify them in OpenRouter's statistics. The requests contain nothing about the user.

Findings from comparing the code with the documentation:

- With the user's own provider key, the reported cost contains only OpenRouter's fee. Skein adds the provider's charge or reports the cost as unknown.
- OpenRouter may return a model name with a date appended. Skein accepts the name only from OpenRouter and only when the remainder matches the configured model.

## Differences between compatible providers

Providers that use the same protocol differ in its optional parts. DeepSeek returns reasoning in `reasoning_content` and rejects later requests with tools if this field is missing from any earlier answer. Skein stores the field with the answer and returns it unchanged to the model that wrote the answer. This has been tested only with a simulated provider.

## Error messages

Provider errors are shortened only if nothing of substance is lost. Reviews found at least ten constructed cases in which shortening removed the useful part, for example the second field of `{"error":"Bad Request","message":"model 'x' is not loaded; load it first"}`. When in doubt, Skein prints the response as received. The test suite contains these cases.
