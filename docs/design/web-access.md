# Web access

Subagents can read public pages and, separately, use a search service. Both are disabled by default. The rules are in [`DESIGN.md`](../../DESIGN.md).

## Reading is not sending

The usual tool for fetching pages allows the model to write the address. An address is also a message: `https://example.org/?q=` can be followed by any text. Such a tool therefore combines two permissions: reading public information and sending arbitrary data. Site lists, filters, and confirmation prompts try to restrict the second permission afterward.

Skein grants only the first permission. A web subagent does not write addresses; it selects a number, and only Skein's record maps that number to an address. The numbered addresses come from the user's messages, from links on pages the subagent has opened, and from search results. In the code, only these sources can create an `Address`.

| Permission | What the model decides | What can be disclosed | Who has it |
|---|---|---|---|
| Open | Which existing address to request | The selection. Ten selections from 40 links carry at most 53 bits | Web subagents |
| Search | The words of a query | Those words, to one service named by the user | Search subagents |
| Send | Anything | Anything | Nobody |

## Separation of private data and the web

A thread that reads the web has no access to the user's material, and a thread with access to that material cannot reach the web. The lead reads the project without network access. A web subagent has no access to the user's directories. If a page misleads the subagent, no private material is available to disclose or send.

The task that the lead writes for the subagent remains a channel. Skein compares the task with the record and rejects it if it copies text found only in private material. This detects copying, not paraphrasing.

This separation is simpler than tracking the origin of all data through one agent, as CaMeL and FIDES do. The CaMeL paper reports 77 percent task completion instead of 84 percent and about 2.8 times as many tokens.

## Pages as files

Skein converts an opened page to text and stores it as a file in the subagent's private directory. The subagent receives an excerpt of about 4,000 bytes and can search the rest with `grep` and `sed` without network access. A citation such as `7.txt:120` has the same form as a reference to a source file, so the application can open the stored page as retrieved.

In a test with 13 pages and questions with known answers, whole pages had a mean size of 22,000 tokens. The first 4,000 tokens contained the answer in 10 cases. Passages selected by counting shared words contained the answer in all 13 cases and used 840 tokens. The first questions used words from the pages. With 20 questions that avoided those words, the same method found only 11 answers. Apple's sentence model performed worse and needed far more processor time. The tool therefore asks the model for alternative words.

Skein parses HTML with `html5gum` and extracts the text itself. On 13 pages, this approach preserved more code, headings, and tables in fewer tokens than five existing converters. Parsers that build a tree needed more than 20 seconds for a hostile page.

Pages that require scripts are not supported. A prototype with WebKit worked, but WebKit's network process is not covered by Skein's sandbox. The protection would depend on WebKit's own rules, which would be weaker than the protection for commands. Chrome did not start inside a sandbox at all.

## Requests

Requests use `GET` over HTTPS, without cookies or credentials. Skein resolves the host name once and rejects private addresses. It connects to the validated address. Skein follows redirects within the same site. It turns a redirect to another site into a new numbered address rather than following it.

Subagents in the same turn share a directory of retrieved pages. If two subagents request the same page, Skein makes one request. The second subagent waits for a file lock, which the operating system releases if the first subagent is killed. Skein also shares failures. With eight subagents and a site that did not respond, this reduced the delay from 160 to 20 seconds. Skein deletes the directory at the end of the turn.

Skein does not tell a subagent that another subagent has read a page because the first subagent might then follow the other subagent's path.

## Search

A model writes a query, and Skein sends it to a company. The first design relied on the copied-text check, which is insufficient because a model can paraphrase. For example, the query "How to dismiss a solicitor" copies nothing from a letter that says the client wants to do so.

The rule therefore depends on what the lead has seen. Until the lead has seen a file, command output, piped input, an image, or an answer derived from those sources, it knows only the user's question and can write the task itself. Afterward, the lead can pass on only the user's own words verbatim.

Search results are numbered addresses with short passages. Skein counts searches separately from cost because the service does not report a price. Skein sends the same query only once per turn and does not share results between threads.

Parallel is currently the only supported search service, and it uses a separate kind of route. Its suggested EU endpoint stores neither queries nor results according to the service's terms. Skein rejected providers' own search tools inside model requests because a model that has seen private data would write the queries, and Skein would learn about them only afterward.

## Independence of sources

Agreement between subagents is weak evidence if they read the same page. *Independence is counted, not hoped for.* The record contains this information because every page has an address and a digest. Reporting to the lead how many answers rely on the same source remains a goal.

## Tests

With scripted models and simulated sites:

- 64 concurrent subagents ran for 40 minutes. Some were killed or stopped. The test compared 69,688 facts with the pages they came from without an error. The checking program could skip long answers without reporting the omission. The program was corrected, and a second 30-minute run checked 52,025 facts, also without an error.
- In 32 kinds of failure, such as slow, endless, malformed, or hostile responses, the tests read all healthy pages correctly and reported each failure.

Four runs with the real model DeepSeek V4.1 Flash as the lead and subagents cost $0.147 in total:

- Three runs produced a complete answer. The first two runs contained 104 quotations, and 100 of them were found verbatim on the pages that the subagents had opened. This checks quotations, not conclusions.
- One run produced no answer and reported that fact. The lead had started the subagents without web access. A lead must now state for each subagent whether that subagent needs web access. The repeated run succeeded.

These are individual runs and do not support statements about success rates.

## Limitations

- A page can contain false information, and an answer based on it can be wrong. Citations show the source, not whether the answer is correct.
- The search service learns the query, and the visited sites learn which pages were requested.
- Search has never been tested with a real service. The simulated service implements Parallel's published API.
- Pages that require a sign-in or scripts cannot be read. PDF files are rejected.
