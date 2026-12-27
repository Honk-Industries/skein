# Costs

## Four kinds of cost

Every request ends with one of four results:

1. **Settled:** the amount that the provider reported.
2. **Zero, with a reason:** for example, a connection that failed before anything was sent.
3. **Not metered:** the request used a subscription. No amount is calculated.
4. **Unknown.** An unknown cost is never shown as zero.

Skein doesn't calculate a cost from tokens and a price list. The price in a route is information for choosing a model. An estimate is used in one place: to decide when a metered thread warns and stops. For this purpose, every unknown cost counts as much as the largest known cost in the thread. These thresholds are not a cap. Only a limit on the provider's API key is one.

## Prices with conditions

Some providers charge a fee for each request, a higher price for long conversations, or different prices at certain hours. Until 2026-12-26, Skein stored these as a sentence in the setting `also`. `skein refresh` compared the sentences, so an improvement to their wording would have been reported as a change of the price. A workaround that ignored differences in wording was rejected, because it could also have hidden a change of the price.

The fee and the conditions are now separate fields (`request_usd` and `conditional`), and only fields are compared. `also` remains as a note by the user, which is displayed but not compared. Sentences written by older versions are recognized by a copy of the code that wrote them, and `skein refresh` replaces them with fields.

## Incomplete reports

If the user has stored a key of their own at OpenRouter, the reported cost contains only OpenRouter's fee, and the provider bills the rest. The response states whose key was used and what the provider charged. Until 2026-12-27, Skein counted the fee as the whole cost if the response didn't state whose key was used. Such a cost is now unknown if the response mentions a charge by the provider or states one that can't be read.

## The ledger that was removed

An earlier version reserved money in a ledger before each request, enforced strict caps and reconciled the result. It was removed because no provider guarantees a maximum price for a request, so the cap could not be enforced. A ledger is also a second account besides the thread's own record, and the two can disagree. Settings that still request a strict cap are rejected, not ignored, so that nobody relies on a protection that no longer exists.

## Continuing after an unknown cost

If a metered thread contains an unknown cost that can't be estimated, Skein doesn't continue automatically. The option `--accept-unknown-cost` continues it. The consent applies to one question.

## Deleted threads

When a thread is deleted, Skein keeps the date, model, billing and cost of each request, without any text. Otherwise the total would decrease. A request that appears in several copies of a thread is counted once. If the copies disagree, the one that contains the result is used.

The first version had four defects in this area. For example, deleting an outdated copy of a thread overwrote the costs of the newer one.

## Local models

The rule for failed requests to a local model needed four corrections:

1. At first, every failed request had an unknown cost, even to a model on the same computer. This was confusing and made real unknown costs less noticeable.
2. Failed local requests were then counted as zero. A review pointed out that a local address can be a proxy for a metered provider.
3. The next version treated failures as unknown once a local route in the thread had reported a cost. This was still wrong for the first request of a thread.
4. The current rule requires positive evidence: a failed request to a `local` route costs zero only if local routes have already answered in this thread, and never at a cost.

Two further places had not been updated, and one test expected the wrong result. Every wrong version erred towards zero.

## Refused requests

OpenRouter documents that it doesn't charge for a request if no response was started. A request that it refuses is therefore recorded as zero, with this reason. A timeout or an interrupted response remains unknown, and so does a refusal by a provider that makes no such statement.

## Display

The model, the billing, the cost so far and the context usage are always visible in the application. In a narrow window, key hints are omitted before any of these. Before a message is sent, the status line describes what Enter will do, including a provider that will receive the thread for the first time.

Three figures are easily confused and therefore shown separately. Context usage is how much of the model's context is used. Cache usage is how much of the last request was read from the provider's cache at a lower price. The cost is what the provider charged.
