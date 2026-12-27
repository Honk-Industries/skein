# Greatest hits

Remarks by Claude, made on 2026-12-26 about the style in ["A register that spread"](lessons.md#a-register-that-spread). They are quoted as they were made. "You" is Skein's owner.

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

## The exhibits

All of these were in the code.

| Before | After |
|---|---|
| `From::Him` | `From::User` |
| `like_his`, a boolean | `reuse_settings` |
| `Ear`, which implements `Listener` | `AnswerListener` |
| `hearken` | `start_follower` |
| `PATIENCE`, 60 seconds | `MAX_RETRY_DELAY` |
| `Errand` | `HelperJob` |
| `murder`, in the tests | `kill_application` |
| `whoever_has_not_seen_the_thread_is_named_before_he_is_sent_it` | `new_recipient_is_named_before_receiving_the_thread` |
| `what_an_editor_saves_while_the_files_are_copied_is_in_nobodys_way` | `concurrent_editor_saves_do_not_disrupt_recording` |
| "One of Skein's that he has made his own is still the one he knows." | "A built-in role the user has customised still counts as the same role." |

The last translation is the one given in conversation.
