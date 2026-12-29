#include "share/atspre_staload.hats"
staload SBF = "libats/SATS/stringbuf.sats"

(* Parse exactly one JSON value from bytes [start, start+len) of [buf] and
   append its SKIPC1 value encoding to [out]. Returns 0 on success. On failure
   returns a nonzero code and writes a human-readable diagnostic to [err]. *)
fun json_parse_bytes
  (buf: !$SBF.stringbuf, start: int, len: int,
   out: !$SBF.stringbuf, err: !$SBF.stringbuf): int

(* Parse bytes [start, start+len) of [buf] by feeding the incremental parser
   in fragments of at most [chunk] bytes. A [chunk] <= 0 feeds one byte at a
   time. Used to verify arbitrary input fragmentation. *)
fun json_parse_bytes_chunked
  (buf: !$SBF.stringbuf, start: int, len: int, chunk: int,
   out: !$SBF.stringbuf, err: !$SBF.stringbuf): int

(* Parse bytes [start, start+len) of [buf] by feeding the first [split] bytes
   and then the remaining bytes to the incremental parser. Requires
   0 <= split <= len. *)
fun json_parse_bytes_split
  (buf: !$SBF.stringbuf, start: int, len: int, split: int,
   out: !$SBF.stringbuf, err: !$SBF.stringbuf): int

(* Parse exactly one JSON value from [inp] until EOF. The input is consumed
   incrementally; no assumption is made about read boundaries. *)
fun json_parse_fileref
  (inp: FILEref, out: !$SBF.stringbuf, err: !$SBF.stringbuf): int

(* Lowercase hexadecimal encoding of a UTF-8 string. *)
fun json_hex_string(text: string): string

(* Lowercase hexadecimal encoding of bytes [start, start+len) in [buf]. *)
fun json_hex_buf(buf: !$SBF.stringbuf, start: int, len: int): string
