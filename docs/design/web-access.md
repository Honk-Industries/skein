# Web access

Subagents can read public pages and, separately, use a search service. Both are disabled by default. The rules are in [`DESIGN.md`](../../DESIGN.md).

## Reading is not sending

The usual tool for fetching pages lets the model write the address. An address is also a message: `https://example.org/?q=` can be followed by any text. Such a tool therefore combines two permissions, reading public information and sending arbitrary data. Site lists, filters and confirmation prompts try to restrict the second one afterwards.

Skein grants only the first. A web subagent doesn't write addresses. It selects a number, and only Skein's record maps the number to an address. The numbered addresses come from the user's messages, from links on pages the subagent has opened, and from search results. In the code, only these sources can create an `Address`.

| Permission | What the model decides | What can be disclosed | Who has it |
|---|---|---|---|
| Open | Which existing address to request | The selection. Ten selections from 40 links carry at most 53 bits | Web subagents |
| Search | The words of a query | Those words, to one service named by the user | Search subagents |
| Send | Anything | Anything | Nobody |

## Separation of private data and the web

A thread that reads the web has no access to the user's material, and a thread with access to that material can't reach the web. The lead reads the project without a network. A web subagent has no directory of the user's. If a page misleads it, there is nothing to disclose and no way to send it.

The task that the lead writes for the subagent remains as a channel. Skein compares it with the record and rejects a task that copies text found only in private material. This detects copying, not paraphrasing.

This separation is simpler than tracking the origin of all data through one agent, as CaMeL and FIDES do. According to its paper, CaMeL solves 77 percent of the tasks instead of 84 percent and needs about 2.8 times as many tokens.

## Pages as files

An opened page is converted to text and stored as a file in the subagent's private directory. The subagent receives an excerpt of about 4,000 bytes and can search the rest with `grep` and `sed`, without a network. A citation such as `7.txt:120` has the same form as a reference to a source file, so the application can open the page as it was retrieved.

In a test with 13 pages and questions with known answers, whole pages had a mean size of 22,000 tokens. The first 4,000 tokens contained the answer in 10 cases. Passages selected by counting shared words contained it in all 13 cases, with 840 tokens. The questions used words from the pages. With 20 questions that avoided these words, the same method found only 11 answers. Apple's sentence model performed worse and needed far more processor time. The tool therefore asks the model for alternative words.

HTML is parsed with `html5gum`, and Skein extracts the text itself. On 13 pages this preserved more code, headings and tables in fewer tokens than five existing converters. Parsers that build a tree needed more than 20 seconds for a hostile page.

Pages that require scripts are not supported. A prototype with WebKit worked, but WebKit's network process is not covered by Skein's sandbox. The protection would depend on WebKit's own rules, which is weaker than the protection for commands. Chrome didn't start inside a sandbox at all.

## Requests

Requests use `GET` over HTTPS, without cookies or credentials. The host name is resolved once, private addresses are rejected, and the address that was checked is the one that is used for the connection. Redirects within the same site are followed. A redirect to another site becomes a new numbered address.

Subagents in the same turn share a directory of retrieved pages. Two subagents that request the same page cause one request: the second waits for a file lock, which the operating system releases if the first is killed. Failures are shared too. With eight subagents and a site that didn't respond, this reduced the delay from 160 to 20 seconds. The directory is deleted at the end of the turn.

A subagent is not told that another subagent has read a page, because it might then follow the other's path.

## Search

A query is written by a model and sent to a company. The first design relied on the check for copied text. That is not sufficient, because a model can paraphrase: the query "How to dismiss a solicitor" copies nothing from a letter that says the client wants to do so.

The rule therefore depends on what the lead has seen. Until it has seen a file, command output, piped input, an image or an answer derived from them, it knows only the user's question and can write the task itself. Afterwards it can pass on only the user's own words, verbatim.

Search results are numbered addresses with short passages. Searches are counted separately from the cost, because the service doesn't report a price. The same query is sent only once per turn. Results are not shared between threads.

A search service is a separate kind of route, currently only Parallel. Its suggested endpoint is the one in the EU, which stores neither queries nor results according to its terms. Providers' own search tools inside a model request were rejected: the queries would be written by a model that has seen private data, and Skein would learn about them only afterwards.

## Independence of sources

Agreement between subagents is weak evidence if they read the same page. *Independence is counted, not hoped for.* The information for this is recorded, because every page has an address and a digest. Reporting to the lead how many answers rely on the same source is still a goal.

## Tests

With scripted models and simulated sites:

- 64 concurrent subagents ran for 40 minutes, with some being killed or stopped. 69,688 facts were compared with the pages they came from, without an error. The program that checked them could skip long answers without reporting it. It was corrected, and a second run of 30 minutes checked 52,025 facts, also without an error.
- In 32 kinds of failure, such as slow, endless, malformed or hostile responses, all healthy pages were read correctly and each failure was reported.

With a real model, DeepSeek V4.1 Flash as lead and subagents, four runs cost $0.147 in total:

- Three runs produced a complete answer. 100 of the 104 quotations in the first two were found verbatim on the pages that the subagents had opened. This checks quotations, not conclusions.
- One run produced no answer, and said so. The lead had started its subagents without web access. A lead must now state for each subagent whether it needs web access. The repeated run succeeded.

These are individual runs and don't support statements about success rates.

## Limitations

- A page can contain false information, and an answer based on it can be wrong. Citations show the source, not whether it is correct.
- The search service learns the query, and the visited sites learn which pages were requested.
- Search has never been tested with a real service. The simulated service implements Parallel's published API.
- Pages that require a sign-in or scripts can't be read. PDF files are rejected.
