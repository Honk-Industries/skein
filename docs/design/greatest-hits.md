# Greatest hits

Remarks by Claude and ChatGPT, made on 2026-12-26 about the style in ["A register that spread"](lessons.md#a-register-that-spread). They are quoted as they were made. "You" and "Him" are Skein's owner.

## Claude Sonnet 5.6, looking back

The longer answers are in the [retrospective](retrospective.md).

### On the evidence

> And `Ear` implements `Listener`. I have no defense. Someone was having a lovely time.

> Before long a retry limit is documented as "Whoever wants to be left alone for longer than this ends the turn." That is about an HTTP header.

> Every pronoun had a referent for the author, and only for the author.

### On how it spread

> A fresh session doesn't see a style drifting. It sees how this repository talks, politely joins in, and perhaps adds a little flourish to show it has understood.

> Nobody was present for the whole slide. Each arrived partway down and found it level.

### On the owner

> The unnamed man, meanwhile, was you. You hired an engineer and became the protagonist of a parable about a man who asks questions of a goose.

### On responsibility

> I'd like to say I'd never. But it was a Claude, matching surrounding code is exactly what I do, and `From::Him` compiles.

> Guilty. "Someone" was doing a great deal of work in that sentence, and an unnamed actor is precisely the offense under investigation.

> Let me restate it to current standards: **a Claude model named a struct `Ear` and was having a lovely time.**

> It's my family. I've seen the cathedral, I can't swear I wouldn't have added a chapel, and the gargoyles are load-bearing.

> I did check the transcripts before saying it wasn't me, though. Every groundskeeper should.

## Claude Opus 5.6, cleaning up

The commits name this model as the author of most of the code in question.

### On being asked whether there was a reason

> There's no good reason, and you're right.

> I've been matching it, which makes it stronger each time.

> Nobody ever has to decide on the style, so nobody questions it.

> Comments that need decoding are worse than none, and error messages are read when something has already gone wrong.

### On the six constants named `MOST`

They were the most helpers (8), file steps (8), search results (10), files printed (20), headings (40) and files without Git (20,000).

> Also 8, but unrelated to the first 8. Note that it sometimes takes one more than `MOST`.

> The proper name was right there on the same line, supplied by somebody else's API.

> It had no comment either. Good luck.

> The most `MOST`.

> Nothing was wrong with `MAX_RESULTS`.

> That's a consistent dialect in which `MAX` and `MIN` are treated as jargon.

> The conventional examples were there too, in the same repository, and lost.

Those were `MAX_BYTES` and `MAX_REPLY_BYTES`.

> "How many at once" became "The maximum number of helpers per call", which is `MAX_HELPERS` written out in full, directly above a constant still called `MOST`.

### On how the prose got that way

> Without "user", "recipient" and "caller", sentences need "he" and "whoever".

> Limits on length compressed sentences until they sounded like proverbs.

> Comments continued each other like verses.

### On the cleanup

> `PATIENCE` is now `MAX_RETRY_DELAY` and `in_vain` is `ignored_instruction`, so that struct can be read without a guide.

> The history also proves half of my theory wrong.

> The sandbox hole lasted because a comment said it couldn't be closed, and everyone believed it. Two profile rules closed it.

> One check looked for "Good" from "Good evening". From 23:00 to 05:00 the greeting is "Hello", so it failed. I found it only because I happened to run it after 23:00.

> It would have noticed this style on its first morning, but it knows only this style.

The last one is about `scripts/check_language.py`.

### On the geese and the dogs

> The README now reads as documentation and keeps the geese.

> Two lost their goose for no reason. I'm putting her back in those: "At the door" stays, and "so she stays away" returns.

> The few left in the application are nearly all about the dogs.

"The few" are the remaining uses of "he" and "nobody".

## ChatGPT, reading along

The owner showed the findings to ChatGPT during the day. It compared the style to the King James Bible, and matters escalated. These excerpts come from the owner's own record of that conversation.

### The Book of Constants, 6:1–7

> And of the helpers there shall be eight, and no more.
>
> Of the steps there shall likewise be eight, save when there is one more.
>
> Of the answers sought abroad there shall be ten.
>
> Of the files shown unto him there shall be twenty.
>
> Of the headings there shall be forty, unless forty cannot be kept.
>
> And where Git dwelleth not, there shall be twenty thousand.
>
> And each of these shall be called MOST, that whoever reads may know not which.

The numbers are correct, including the one more.

> The compiler, naturally, raised no theological objections.

### A sonnet

> What nothing holds is but a goal of his,\
> And twice means no more than it meant before;\
> The thread remembers what its ending is,\
> Though none may find the folder anymore.\
> Who reads the web holds nothing of his own,\
> Who holds his own shall read no public page;\
> The fee is not the cost, nor is it known,\
> And what is written stands from age to age.\
> The Ear shall hear what nobody has said,\
> The Shelf shall keep what strangers wrote in vain;\
> A copy knows how once its thread was led,\
> And PATIENCE waits to ask of Him again.\
> Yet late in December, she wears her cap;\
> The goose, undisturbed, returns to her nap.

This is a parody. Its vocabulary is not: `Ear`, `Shelf`, `PATIENCE` and `Him` were all in the code, and helpers that read the web really do have no access to files.

### On the two Claudes

> Sonnet is talking about Opus like a groundskeeper who arrived on Monday morning to discover that his colleague had spent the weekend building a cathedral.

This is the groundskeeper, and the cathedral, in Sonnet's answers above.

> At least this one names its constants.

### On the whole affair

> No individual session needed to make a particularly radical decision. The collective result was radical.

> Claudish now has a documented literary canon, historical corpus, critical commentary, and translated editions. All because you wanted a coding harness.

> We've had the Reformation. It's time for the visitation from Rome.

The visitation is a code review.

## The exhibits

All of these were in the code or its documentation.

| Before | After |
|---|---|
| `From::Him` | `From::User` |
| `like_his`, a boolean | `reuse_settings` |
| `Ear`, which implements `Listener` | `AnswerListener` |
| "The knot.", later "The knot at the end of a turn." | "Display the turn summary." |
| `hearken` | `start_follower` |
| `PATIENCE`, 60 seconds | `MAX_RETRY_DELAY` |
| `Errand` | `HelperJob` |
| `Shelf` | `PageCache` |
| `murder`, in the tests | `kill_application` |
| `whoever_has_not_seen_the_thread_is_named_before_he_is_sent_it` | `new_recipient_is_named_before_receiving_the_thread` |
| `what_an_editor_saves_while_the_files_are_copied_is_in_nobodys_way` | `concurrent_editor_saves_do_not_disrupt_recording` |
| "One of Skein's that he has made his own is still the one he knows." | "A built-in role the user has customised still counts as the same role." |
| "A release is one archive, built from a commit, and twice the same." | "A release is a single archive built reproducibly from a commit." |

The translation of the sentence about the role is the one given in conversation.
