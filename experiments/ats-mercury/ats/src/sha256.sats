#include "share/atspre_staload.hats"
staload SBF = "libats/SATS/stringbuf.sats"

(* SHA-256 over bytes in [buf] at [start, start+len). Returns lowercase hex. *)
fun sha256_hex_buf
  (buf: !$SBF.stringbuf, start: int, len: int): string

(* SHA-256 over the concatenation of [abuf] (first [alen] bytes) and
   [bbuf] starting at [bstart] with [blen] bytes. Returns lowercase hex. *)
fun sha256_hex_pair
  (abuf: !$SBF.stringbuf, alen: int,
   bbuf: !$SBF.stringbuf, bstart: int, blen: int): string

(* SHA-256 over a NUL-terminated string. Returns lowercase hex. *)
fun sha256_hex_string(text: string): string
