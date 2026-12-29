#include "share/atspre_staload.hats"

(* Terminal sanitisation matching shared/src/text.rs. *)
fun text_sanitize(text: string): string
fun text_single_line(text: string): string

(* Decode UTF-8 to one Unicode scalar value at byte offset [at].
   Returns the codepoint and stores its byte length in [len].
   Invalid UTF-8 yields -1 and consumes one byte. *)
fun text_decode_at(text: string, at: int, len: &int? >> int): int

(* Display width of a Unicode scalar value and of a UTF-8 string. *)
fun text_char_width(cp: int): int
fun text_display_width(text: string): int

(* Width-aware padding and truncation. *)
fun text_pad_right(text: string, width: int): string
fun text_pad_left(text: string, width: int): string
fun text_truncate_width(text: string, max: int): string

(* Wrap text to [width] display cells. Existing newlines start new lines.
   Lines are joined with '\n'. Width <= 0 returns the text unchanged. *)
fun text_wrap(text: string, width: int): string

(* Remove ANSI CSI/OSC control sequences, then sanitise. Used for untrusted
   model and file output shown in the terminal. *)
fun text_strip_ansi(text: string): string
