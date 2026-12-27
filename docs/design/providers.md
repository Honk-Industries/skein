# Providers

## Routes

A route is a file that defines the address, model, provider, billing (`metered`, `subscription` or `local`), effort, service tier and, for metered routes, a price with the date on which it was checked. A route is selected as a whole, so that a different model can't be selected without noticing that the billing changes as well.

A route contains three kinds of information, which change under different conditions:

| Kind | Examples | Change |
|---|---|---|
| Chosen by the user | Model, provider, effort, address, tier, extra settings | The thread doesn't continue until the user accepts the change |
| Published by the provider | Price, context size | Displayed before the next request |
| Observed | The price at the time of a request, cached tokens | Never, because it is part of the record |

`skein add` creates a route. For OpenRouter it looks up providers, prices and efforts in the public list, without a key and without a request to a model. Adding a route doesn't allow any role to use it. `skein refresh` updates the price and the context size and changes nothing else in the file.

The setting `request` passes additional parameters to a provider. Parameters that are known to replace Skein's own settings, select another model or let the provider run tools are rejected. The list can't be complete. A review bypassed an earlier version with `max_completion_tokens`, a second name for a limit that was listed under its first.

## Retries

One step sends one request, with one exception. If OpenRouter or a local model reports HTTP 429 or 503, Skein retries up to three times after a delay. The exact conditions are in `DESIGN.md`. A lost response is never retried automatically, because it may have been billed and the model may have completed it.

## ChatGPT subscriptions

Skein uses its own registration with OpenAI's sign-in and never a token that belongs to another program. No price applies to a subscription, so the limits on requests, commands and time bound the usage.

A program can't determine whether the purchase of additional credits is disabled in the account. `skein config` asks the user and records the date of the confirmation. A review found that input typed before the question appeared could answer it. Skein now discards earlier input and accepts only a complete line typed on a terminal while the question is displayed.

## Claude subscriptions

Three ways to use a Claude subscription were examined:

| | The installed `claude` program | API sign-in | Copying the subscription's token |
|---|---|---|---|
| Billing | Subscription | Per request | Subscription |
| Who runs the agent loop | Claude Code | Skein | Skein |
| Exact record of each request | No | Yes | Yes |
| Permitted by Anthropic's terms | Yes, for the unmodified program and the user's own subscription | Yes | No |

Skein uses the first. The loss of control is limited by removing everything from Claude Code that can be removed: its built-in tools are disabled, it is offered only Skein's tools, and it stores no session. Each turn receives the conversation from Skein's journal, so a thread can continue on any other route.

A subscription can have extra usage enabled, in which case requests beyond the allowance are billed. Claude Code reports extra usage only after a response has started, and afterwards only when the status changes. Skein therefore runs no command of a turn until Claude Code has reported the billing status once. If extra usage is reported, Skein stores a marker that disables every route through Claude Code until the user deletes it. The request that reveals extra usage may already have been billed.

Claude's reasoning blocks are bound to the prompt and the tools that preceded them. If either changes, a request that contains them is rejected permanently. Skein omits them after such a change, but only for Claude, because other models may need them.

Codex was considered as a similar transport for ChatGPT subscriptions and rejected. It keeps its own command runner and sub-agents even with all options disabled, and Skein supports these subscriptions directly.

The following have not been observed in practice: renewing a sign-in within the sandbox, reaching the usage limit, and extra usage.

## OpenRouter

OpenRouter provides many models from many providers at one address. By default it selects a provider automatically. Skein configures it as follows:

- Every route names its provider, and fallbacks to other providers and models are disabled.
- Truncating long conversations is disabled.
- OpenRouter silently substitutes the nearest effort if a model doesn't support the requested one. A route therefore lists the supported efforts, and Skein rejects others.
- Requests carry Skein's name, so that the user can identify them in OpenRouter's statistics. They contain nothing about the user.

Findings from comparing the code with the documentation:

- With a provider key of the user's own, the reported cost contains only OpenRouter's fee. Skein adds the provider's charge or reports the cost as unknown.
- OpenRouter may return a model name with a date appended. Skein accepts it only from OpenRouter and only if the rest of the name matches.

## Differences between compatible providers

Providers with the same protocol differ in its optional parts. DeepSeek returns reasoning in `reasoning_content` and rejects later requests with tools if this field is missing from any earlier answer. Skein stores the field with the answer and returns it unchanged to the model that wrote it. This has been tested only with a simulated provider.

## Error messages

Provider errors are shortened only if nothing of substance is lost. Reviews found at least ten constructed cases in which shortening removed the useful part, for example the second field of `{"error":"Bad Request","message":"model 'x' is not loaded; load it first"}`. In doubt, Skein prints the response as it was received. The test suite contains these cases.
