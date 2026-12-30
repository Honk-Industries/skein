# Costs

## Four kinds of cost

Skein classifies the cost of every request as one of four kinds:

1. **Settled:** the amount that the provider reported.
2. **Zero, with a reason:** for example, a connection that failed before anything was sent.
3. **Unmetered subscription usage:** the request used a subscription. Skein calculates no amount.
4. **Unknown.** An unknown cost is never shown as zero.

Skein does not calculate a cost from tokens and a price list. The price in a route is information for choosing a model. Skein uses an estimate only to decide when a metered thread warns and stops. For this purpose, every unknown cost counts as much as the largest known cost in the thread. These thresholds are not a cap. Only a limit on the provider's API key is a cap.

## Prices with conditions

Some providers charge a fee for each request, a higher price for long conversations, or different prices at certain hours. Until 2026-12-26, Skein stored the fees and conditions as a sentence in the setting `also`. `skein refresh` compared the sentences, so improved wording would have been reported as a price change. Skein rejected a workaround that ignored wording differences because it could also hide a price change.

Skein now stores the fee and conditions in separate fields (`request_usd` and `conditional`) and compares only those fields. `also` remains a user note. Skein displays it but does not compare it. Skein recognizes sentences written by older versions with a copy of the code that wrote them, and `skein refresh` replaces them with fields.

## Incomplete reports

If the user stores a personal key at OpenRouter, the reported cost contains only OpenRouter's fee, and the provider bills the rest. The response states whose key was used and what the provider charged. Until 2026-12-27, Skein counted the fee as the whole cost if the response did not state whose key was used. Skein now classifies the cost as unknown if the response mentions a provider charge or contains an unreadable charge.

## The ledger that was removed

An earlier version reserved money in a ledger before each request, enforced strict caps, and reconciled the result. Skein removed the ledger because no provider guarantees a maximum price for a request, so Skein could not enforce the cap. A ledger also maintains a second account in addition to the thread's own record, and the two can disagree. Skein rejects settings that still request a strict cap instead of ignoring them, so no one relies on a protection that no longer exists.

## Continuing after an unknown cost

If a metered thread contains an unknown cost that cannot be estimated, Skein does not continue the thread automatically. The option `--accept-unknown-cost` continues the thread. Consent applies to one question.

## Deleted threads

When a thread is deleted, Skein keeps the request date, model, provider, billing information, token counts, duration, cost, subagent attribution, and identifiers required to prevent duplicate accounting, without any text. Otherwise, the reported total would decrease after deletion. A request that appears in several copies of a thread is counted once. If the copies disagree, Skein uses the copy that contains the result.

The first version had four defects in this area. For example, deleting an outdated copy of a thread overwrote the costs of the newer one.

## Local models

The rule for failed requests to a local model needed four corrections:

1. At first, every failed request had an unknown cost, even to a model on the same computer. This was confusing and made real unknown costs less noticeable.
2. Failed local requests were then counted as zero. A review pointed out that a local address can be a proxy for a metered provider.
3. The next version treated failures as unknown once a local route in the thread had reported a cost. This was still wrong for the first request of a thread.
4. Skein uses earlier free replies to estimate some incomplete local responses.
   It never applies that inference to HTTP 429 or 503. A proxy can charge for
   a later attempt even when earlier requests were free. Only verified zero
   cost for the current attempt permits an automatic retry.

Two further places had not been updated, and one test expected the wrong result. Every wrong version erred toward zero.

## Refused requests

OpenRouter documents that it does not charge for a request if no response was started. Skein records a refusal as zero only when the HTTP status establishes that no response started. HTTP 408, 429, and 5xx responses other than 503 remain unknown because they may have started a response or incurred a charge. A timeout or an interrupted response also remains unknown, as does a refusal by a provider that makes no such statement.

## Display

The model, the billing, the cost so far, and the context usage are always visible in the application. In a narrow window, Skein omits key hints before any of these figures. Before a message is sent, the status line describes what Enter will do. It also names a provider that will receive the thread for the first time.

Skein shows three easily confused figures separately. Context usage is the portion of the model's context in use. Cache usage is the portion of the last request that the provider read from its cache at a lower price. The cost is what the provider charged.
