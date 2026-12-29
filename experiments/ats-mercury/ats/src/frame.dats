#define ATS_DYNLOADFLAG 0
#include "share/atspre_staload.hats"
staload SBF = "libats/SATS/stringbuf.sats"
staload _ = "libats/DATS/stringbuf.dats"
staload SHA = "./sha256.sats"
staload "./frame.sats"

%{#
#include <stdio.h>
#include <unistd.h>
#include <fcntl.h>
#include <sys/file.h>
#include <sys/stat.h>
#include <errno.h>
%}

extern fun c_fwrite(buf: string, size: int, count: int, out: FILEref): int = "mac#fwrite"
extern fun c_fflush(out: FILEref): int = "mac#fflush"
extern fun c_fileno(out: FILEref): int = "mac#fileno"
extern fun c_fsync(fd: int): int = "mac#fsync"
extern fun c_fcntl3(fd: int, cmd: int, arg: int): int = "mac#fcntl"
extern fun c_ftruncate(fd: int, len: int): int = "mac#ftruncate"
extern fun c_flock(fd: int, how: int): int = "mac#flock"
extern fun c_rename(old: string, new: string): int = "mac#rename"
extern fun c_unlink(path: string): int = "mac#unlink"
extern fun c_mkdir(path: string, mode: int): int = "mac#mkdir"
extern fun c_chmod(path: string, mode: int): int = "mac#chmod"
extern fun c_getpid(): int = "mac#getpid"

macdef F_FULLFSYNC = $extval(int, "F_FULLFSYNC")

fn ulit(x: int): ulint = g0int2uint_int_ulint(x)
fn int_of_ulint(x: ulint): int = g0uint2int_uint_int(g0uint2uint_ulint_uint(x))
fn max_ulint(): ulint = g0uint_lnot_ulint(ulit(0))
fn uadd(a: ulint, b: ulint): ulint = g0uint_add_ulint(a, b)
fn usub(a: ulint, b: ulint): ulint = g0uint_sub_ulint(a, b)
fn umul(a: ulint, b: ulint): ulint = g0uint_mul_ulint(a, b)
fn udiv(a: ulint, b: ulint): ulint = g0uint_div_ulint(a, b)
fn ueq(a: ulint, b: ulint): bool = g0uint_eq_ulint(a, b)
fn ugt(a: ulint, b: ulint): bool = g0uint_gt_ulint(a, b)
fn uis0(a: ulint): bool = g0uint_iseqz_ulint(a)
fn izero(x: int): bool = g0int_eq_int(x, 0)

fn sz_of(x: int): size_t = g1ofg0_uint(g0int2uint_int_size(x))

fun sbf_take_string(sbf: $SBF.stringbuf): string = let
  val sp = $SBF.stringbuf_takeout_all(sbf)
  val () = $SBF.stringbuf_free(sbf)
  val s = strptr2string(sp)
in
  g0ofg1_string(s)
end

fun err_append(err: !$SBF.stringbuf, msg: string): void = let
  val _ = $SBF.stringbuf_insert_string(err, msg)
in
  ()
end

fn buf_len(buf: !$SBF.stringbuf): int = sz2i($SBF.stringbuf_get_size(buf))

fn byte_at(buf: !$SBF.stringbuf, i: int): int = let
  val v = $SBF.stringbuf_get_at(buf, sz_of(i))
in
  if v < 0 then ~1 else v
end

implement frame_ulint_to_string(n) = let
  val sbf = $SBF.stringbuf_make_nil(24)
  val _ = $SBF.stringbuf_insert_ulint(sbf, n)
in
  sbf_take_string(sbf)
end

implement frame_ascii_slice_string(buf, start, len) = let
  val sbf = $SBF.stringbuf_make_nil(16)
  var i: int = 0
in
  while (i < len) {
    val b = byte_at(buf, start + i)
    val c = checkast_charNZ(int2char0(if b < 0 then 32 else b), "ascii")
    val _ = $SBF.stringbuf_insert_char(sbf, c)
    val () = i := i + 1
  };
  sbf_take_string(sbf)
end

implement frame_genesis() =
  "0000000000000000000000000000000000000000000000000000000000000000"

implement frame_tail_kind(tail) =
  case tail of
  | FrameTail_clean() => "clean"
  | FrameTail_torn(_, _) => "torn"
  | FrameTail_corrupt(_, _) => "corrupt"

implement frame_tail_offset(tail) =
  case tail of
  | FrameTail_clean() => ulit(0)
  | FrameTail_torn(off, _) => off
  | FrameTail_corrupt(off, _) => off

implement frame_tail_detail(tail) =
  case tail of
  | FrameTail_clean() => ""
  | FrameTail_torn(_, detail) => detail
  | FrameTail_corrupt(_, detail) => detail

fn detail_corrupt(why: string, seq: ulint, at: int): string = let
  val sbf = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(sbf, why)
  val _ = $SBF.stringbuf_insert_string(sbf, " at seq ")
  val _ = $SBF.stringbuf_insert_string(sbf, frame_ulint_to_string(seq))
  val _ = $SBF.stringbuf_insert_string(sbf, ", offset ")
  val _ = $SBF.stringbuf_insert_string(sbf, frame_ulint_to_string(ulit(at)))
in
  sbf_take_string(sbf)
end

fn detail_torn(seq: ulint, at: int): string = let
  val sbf = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(sbf, "incomplete record at seq ")
  val _ = $SBF.stringbuf_insert_string(sbf, frame_ulint_to_string(seq))
  val _ = $SBF.stringbuf_insert_string(sbf, ", offset ")
  val _ = $SBF.stringbuf_insert_string(sbf, frame_ulint_to_string(ulit(at)))
in
  sbf_take_string(sbf)
end

fn corrupt_tail(why: string, seq: ulint, at: int): FrameTail =
  FrameTail_corrupt(ulit(at), detail_corrupt(why, seq, at))

fn torn_tail(seq: ulint, at: int): FrameTail =
  FrameTail_torn(ulit(at), detail_torn(seq, at))

fn header_ascii_ok(buf: !$SBF.stringbuf, start: int, len: int): bool = let
  var i: int = 0
  var ok: bool = true
in
  while (ok && i < len) {
    val b = byte_at(buf, start + i)
    val () = if b < 32 || b >= 127 then ok := false else ()
    val () = i := i + 1
  };
  ok
end

fn utf8_cont(b: int): bool = b >= 128 && b <= 191

implement frame_utf8_valid(buf, start, len) = let
  var i: int = 0
  var ok: bool = true
in
  while (ok && i < len) {
    val b0 = byte_at(buf, start + i)
    val () =
      if b0 < 128 then i := i + 1
      else if b0 >= 194 && b0 <= 223 then
        (if i + 1 >= len || ~(utf8_cont(byte_at(buf, start + i + 1))) then ok := false else i := i + 2)
      else if b0 = 224 then
        (if i + 2 >= len then ok := false
         else let val b1 = byte_at(buf, start + i + 1) val b2 = byte_at(buf, start + i + 2) in
           if b1 >= 160 && b1 <= 191 && utf8_cont(b2) then i := i + 3 else ok := false
         end)
      else if b0 >= 225 && b0 <= 236 then
        (if i + 2 >= len || ~(utf8_cont(byte_at(buf, start + i + 1))) || ~(utf8_cont(byte_at(buf, start + i + 2)))
         then ok := false else i := i + 3)
      else if b0 = 237 then
        (if i + 2 >= len then ok := false
         else let val b1 = byte_at(buf, start + i + 1) val b2 = byte_at(buf, start + i + 2) in
           if b1 >= 128 && b1 <= 159 && utf8_cont(b2) then i := i + 3 else ok := false
         end)
      else if b0 >= 238 && b0 <= 239 then
        (if i + 2 >= len || ~(utf8_cont(byte_at(buf, start + i + 1))) || ~(utf8_cont(byte_at(buf, start + i + 2)))
         then ok := false else i := i + 3)
      else if b0 = 240 then
        (if i + 3 >= len then ok := false
         else let val b1 = byte_at(buf, start + i + 1) val b2 = byte_at(buf, start + i + 2) val b3 = byte_at(buf, start + i + 3) in
           if b1 >= 144 && b1 <= 191 && utf8_cont(b2) && utf8_cont(b3) then i := i + 4 else ok := false
         end)
      else if b0 >= 241 && b0 <= 243 then
        (if i + 3 >= len || ~(utf8_cont(byte_at(buf, start + i + 1))) || ~(utf8_cont(byte_at(buf, start + i + 2))) || ~(utf8_cont(byte_at(buf, start + i + 3)))
         then ok := false else i := i + 4)
      else if b0 = 244 then
        (if i + 3 >= len then ok := false
         else let val b1 = byte_at(buf, start + i + 1) val b2 = byte_at(buf, start + i + 2) val b3 = byte_at(buf, start + i + 3) in
           if b1 >= 128 && b1 <= 143 && utf8_cont(b2) && utf8_cont(b3) then i := i + 4 else ok := false
         end)
      else ok := false
  };
  ok
end

fn is_digit_byte(b: int): bool = b >= 48 && b <= 57

fn is_hex_byte(b: int): bool =
  (b >= 48 && b <= 57) || (b >= 65 && b <= 70) || (b >= 97 && b <= 102)

fn slice_all_digits(buf: !$SBF.stringbuf, start: int, len: int): bool =
  if len <= 0 then false
  else let
    var i: int = 0
    var ok: bool = true
  in
    while (ok && i < len) {
      val () = if ~(is_digit_byte(byte_at(buf, start + i))) then ok := false else ()
      val () = i := i + 1
    };
    ok
  end

fn slice_all_hex(buf: !$SBF.stringbuf, start: int, len: int): bool =
  if len <= 0 then false
  else let
    var i: int = 0
    var ok: bool = true
  in
    while (ok && i < len) {
      val () = if ~(is_hex_byte(byte_at(buf, start + i))) then ok := false else ()
      val () = i := i + 1
    };
    ok
  end

fn slice_all_hex_of_string(s: string): bool = let
  val sbf = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(sbf, s)
  val n = sz2i(string0_length(s))
  val r = slice_all_hex(sbf, 0, n)
  val () = $SBF.stringbuf_free(sbf)
in
  r
end

typedef Token = @{ ok = bool, s = int, n = int }

fun find_token_end(buf: !$SBF.stringbuf, hstart: int, hlen: int, pos: int): int =
  if pos >= hlen then hlen
  else if byte_at(buf, hstart + pos) = 32 then pos
  else find_token_end(buf, hstart, hlen, pos + 1)

fun token_get(buf: !$SBF.stringbuf, hstart: int, hlen: int, pos: int, idx: int): Token =
  if pos > hlen then @{ ok = false, s = 0, n = 0 }
  else let
    val e = find_token_end(buf, hstart, hlen, pos)
  in
    if idx = 0 then @{ ok = true, s = pos, n = e - pos }
    else if e >= hlen then @{ ok = false, s = 0, n = 0 }
    else token_get(buf, hstart, hlen, e + 1, idx - 1)
  end

fun token_count(buf: !$SBF.stringbuf, hstart: int, hlen: int, pos: int): int =
  if pos > hlen then 0
  else let
    val e = find_token_end(buf, hstart, hlen, pos)
  in
    if e >= hlen then 1
    else 1 + token_count(buf, hstart, hlen, e + 1)
  end

fn token_eq_string(buf: !$SBF.stringbuf, hstart: int, tok: Token, want: string): bool =
  if ~(tok.ok) then false
  else let
    val s = frame_ascii_slice_string(buf, hstart + tok.s, tok.n)
  in
    s = want
  end

fn token_starts_string(buf: !$SBF.stringbuf, hstart: int, tok: Token, want: string): bool =
  if ~(tok.ok) then false
  else if tok.n > sz2i(string0_length(want)) then false
  else let
    val wsbf = $SBF.stringbuf_make_nil(16)
    val _ = $SBF.stringbuf_insert_string(wsbf, want)
    var i: int = 0
    var ok: bool = true
    val () = while (ok && i < tok.n) {
      val a = byte_at(buf, hstart + tok.s + i)
      val b = byte_at(wsbf, i)
      val () = if a != b then ok := false else ()
      val () = i := i + 1
    }
  in
    let val () = $SBF.stringbuf_free(wsbf) in ok end
  end

typedef U64Parse = @{ ok = bool, v = ulint }

fn parse_u64_slice(buf: !$SBF.stringbuf, start: int, len: int): U64Parse =
  if len <= 0 then @{ ok = false, v = ulit(0) }
  else let
    val maxv = max_ulint()
    val div10 = udiv(maxv, ulit(10))
    var i: int = 0
    var acc: ulint = ulit(0)
    var ok: bool = true
  in
    while (ok && i < len) {
      val b = byte_at(buf, start + i)
      val () =
        if ~is_digit_byte(b) then ok := false
        else let
          val d = ulit(b - 48)
          val () =
            if ugt(acc, div10) then ok := false
            else if ueq(acc, div10) && ugt(d, ulit(5)) then ok := false
            else acc := uadd(umul(acc, ulit(10)), d)
        in
          ()
        end
      val () = i := i + 1
    };
    @{ ok = ok, v = acc }
  end

fn meta_ok(layout: string, which: int, buf: !$SBF.stringbuf, hstart: int, tok: Token): bool =
  if which = 0 then tok.ok && tok.n > 0
  else if which = 1 then
    (if ~(tok.ok) then false
     else let
       val s = frame_ascii_slice_string(buf, hstart + tok.s, tok.n)
     in
       s = "user_message" || s = "assistant_message" ||
       s = "dispatch_intent" || s = "dispatch_receipt" ||
       s = "dispatch_error" || s = "tool_intent" || s = "tool_receipt"
     end)
  else if which = 2 then tok.ok && tok.n > 0
  else if which = 3 then
    (if ~(tok.ok) then false
     else if tok.n = 1 && byte_at(buf, hstart + tok.s) = 45 then true
     else slice_all_hex(buf, hstart + tok.s, tok.n) && tok.n = 64)
  else if which = 4 then tok.ok && slice_all_digits(buf, hstart + tok.s, tok.n)
  else false

fn kind_partial_ok(buf: !$SBF.stringbuf, hstart: int, tok: Token): bool =
  token_starts_string(buf, hstart, tok, "user_message") ||
  token_starts_string(buf, hstart, tok, "assistant_message") ||
  token_starts_string(buf, hstart, tok, "dispatch_intent") ||
  token_starts_string(buf, hstart, tok, "dispatch_receipt") ||
  token_starts_string(buf, hstart, tok, "dispatch_error") ||
  token_starts_string(buf, hstart, tok, "tool_intent") ||
  token_starts_string(buf, hstart, tok, "tool_receipt")

fn meta_ok_partial(layout: string, which: int, buf: !$SBF.stringbuf, hstart: int, tok: Token): bool =
  if which = 0 then tok.ok && tok.n > 0
  else if which = 1 then
    (if ~(tok.ok) then false else kind_partial_ok(buf, hstart, tok))
  else if which = 2 then tok.ok && tok.n > 0
  else if which = 3 then
    (if ~(tok.ok) then false
     else if tok.n = 1 && byte_at(buf, hstart + tok.s) = 45 then true
     else slice_all_hex(buf, hstart + tok.s, tok.n) && (tok.n = 64 || tok.n < 64))
  else if which = 4 then tok.ok && slice_all_digits(buf, hstart + tok.s, tok.n)
  else false

fn header_ok
  (layout: string, buf: !$SBF.stringbuf, hstart: int, hlen: int,
   seq: ulint, prev: string, torn: bool): bool =
  if ~(header_ascii_ok(buf, hstart, hlen)) then false
  else let
    val meta_end = g0int_add_int(2, if layout = "HLOG1" then 5 else 0)
    val full = g0int_add_int(meta_end, 3)
    val ntok = token_count(buf, hstart, hlen, 0)
  in
    if ntok > full || (~torn && ntok != full) then false
    else let
      val seqstr = frame_ulint_to_string(seq)
      var i: int = 0
      var ok: bool = true
    in
      while (ok && i < ntok) {
        val tok = token_get(buf, hstart, hlen, 0, i)
        val partial = torn && i + 1 = ntok
        val () =
          if i = 0 then
            (if tok.n <= 0 then ok := false
             else if partial then
               (if ~(token_starts_string(buf, hstart, tok, layout)) then ok := false else ())
             else if ~(token_eq_string(buf, hstart, tok, layout)) then ok := false else ())
          else if partial && tok.n = 0 then ()
          else if i = 1 then
            (if partial then
               (if ~(token_starts_string(buf, hstart, tok, seqstr)) then ok := false else ())
             else if ~(token_eq_string(buf, hstart, tok, seqstr)) then ok := false else ())
          else if i < meta_end then
            (if layout = "HLOG1" then
               (if partial then
                  (if ~(meta_ok_partial(layout, i - 2, buf, hstart, tok)) then ok := false else ())
                else if ~(meta_ok(layout, i - 2, buf, hstart, tok)) then ok := false else ())
             else ok := false)
          else if i = meta_end then
            (if ~(slice_all_digits(buf, hstart + tok.s, tok.n))
             then ok := false
             else let val p = parse_u64_slice(buf, hstart + tok.s, tok.n) in
               if ~(p.ok) then ok := false else ()
             end)
          else if i = meta_end + 1 then
            (if partial then
               (if ~(token_starts_string(buf, hstart, tok, prev)) then ok := false else ())
             else if ~(token_eq_string(buf, hstart, tok, prev)) then ok := false else ())
          else
            (if ~(slice_all_hex(buf, hstart + tok.s, tok.n) &&
                  (tok.n = 64 || (partial && tok.n < 64)))
             then ok := false else ())
        val () = i := i + 1
      };
      ok
    end
  end

fn buf_match_string(buf: !$SBF.stringbuf, at: int, pat: string, plen: int): bool = let
  val n = buf_len(buf)
in
  if at < 0 || plen < 0 || at + plen > n then false
  else let
    val psbf = $SBF.stringbuf_make_nil(16)
    val _ = $SBF.stringbuf_insert_string(psbf, pat)
    var i: int = 0
    var ok: bool = true
    val () = while (ok && i < plen) {
      val a = byte_at(buf, at + i)
      val b = byte_at(psbf, i)
      val () = if a != b then ok := false else ()
      val () = i := i + 1
    }
  in
    let val () = $SBF.stringbuf_free(psbf) in ok end
  end
end

fn buf_match_sbf(buf: !$SBF.stringbuf, at: int, pat: !$SBF.stringbuf, plen: int): bool = let
  val n = buf_len(buf)
in
  if at < 0 || plen < 0 || at + plen > n then false
  else let
    var i: int = 0
    var ok: bool = true
  in
    while (ok && i < plen) {
      val a = byte_at(buf, at + i)
      val b = byte_at(pat, i)
      val () = if a != b then ok := false else ()
      val () = i := i + 1
    };
    ok
  end
end

fn trailer_build(sha: string): string = let
  val sbf = $SBF.stringbuf_make_nil(80)
  val _ = $SBF.stringbuf_insert_string(sbf, "\nEND ")
  val _ = $SBF.stringbuf_insert_string(sbf, sha)
  val _ = $SBF.stringbuf_insert_string(sbf, "\n")
in
  sbf_take_string(sbf)
end

fn marker_build(sha: string): string = let
  val sbf = $SBF.stringbuf_make_nil(80)
  val _ = $SBF.stringbuf_insert_string(sbf, "END ")
  val _ = $SBF.stringbuf_insert_string(sbf, sha)
  val _ = $SBF.stringbuf_insert_string(sbf, "\n")
in
  sbf_take_string(sbf)
end

implement frame_digest
  (layout, seq, meta_count, m0, m1, m2, m3, m4, prev, buf, pstart, plen) = let
  val pbuf = $SBF.stringbuf_make_nil(128)
  val _ = $SBF.stringbuf_insert_string(pbuf, layout)
  val _ = $SBF.stringbuf_insert_string(pbuf, "|")
  val _ = $SBF.stringbuf_insert_string(pbuf, frame_ulint_to_string(seq))
  val _ = $SBF.stringbuf_insert_string(pbuf, "|")
  val () = if meta_count > 0 then let val _ = $SBF.stringbuf_insert_string(pbuf, m0) in let val _ = $SBF.stringbuf_insert_string(pbuf, "|") in () end end else ()
  val () = if meta_count > 1 then let val _ = $SBF.stringbuf_insert_string(pbuf, m1) in let val _ = $SBF.stringbuf_insert_string(pbuf, "|") in () end end else ()
  val () = if meta_count > 2 then let val _ = $SBF.stringbuf_insert_string(pbuf, m2) in let val _ = $SBF.stringbuf_insert_string(pbuf, "|") in () end end else ()
  val () = if meta_count > 3 then let val _ = $SBF.stringbuf_insert_string(pbuf, m3) in let val _ = $SBF.stringbuf_insert_string(pbuf, "|") in () end end else ()
  val () = if meta_count > 4 then let val _ = $SBF.stringbuf_insert_string(pbuf, m4) in let val _ = $SBF.stringbuf_insert_string(pbuf, "|") in () end end else ()
  val _ = $SBF.stringbuf_insert_string(pbuf, prev)
  val _ = $SBF.stringbuf_insert_string(pbuf, "|")
  val plen_prefix = buf_len(pbuf)
  val out = $SHA.sha256_hex_pair(pbuf, plen_prefix, buf, pstart, plen)
  val () = $SBF.stringbuf_free(pbuf)
in
  out
end

fn find_newline(buf: !$SBF.stringbuf, at: int, n: int): int = let
  var i: int = at
  var found: int = ~1
in
  while (found < 0 && i < n) {
    val () = if byte_at(buf, i) = 10 then found := i else ()
    val () = i := i + 1
  };
  found
end

implement frame_read_one(layout, buf, at, seq, prev) = let
  val n = buf_len(buf)
  val nl = find_newline(buf, at, n)
in
  if nl < 0 then let
    val hlen = n - at
  in
    if header_ok(layout, buf, at, hlen, seq, prev, true) then
      FrameStep_tail(torn_tail(seq, at))
    else
      FrameStep_tail(corrupt_tail("malformed header", seq, at))
  end else let
    val hlen = nl - at
    val header_valid_utf8 = frame_utf8_valid(buf, at, hlen)
  in
    if ~(header_valid_utf8) then
      FrameStep_tail(corrupt_tail("non-UTF-8 header", seq, at))
    else if layout = "HJNL2" then let
      val ntok = token_count(buf, at, hlen, 0)
      val t0 = token_get(buf, at, hlen, 0, 0)
      val t1 = token_get(buf, at, hlen, 0, 1)
      val t2 = token_get(buf, at, hlen, 0, 2)
      val t3 = token_get(buf, at, hlen, 0, 3)
      val t4 = token_get(buf, at, hlen, 0, 4)
      val seqstr = frame_ulint_to_string(seq)
      val ascii_ok = header_ascii_ok(buf, at, hlen)
      val basic_ok =
        ascii_ok && ntok = 5 &&
        token_eq_string(buf, at, t0, layout) &&
        token_eq_string(buf, at, t1, seqstr) &&
        token_eq_string(buf, at, t3, prev) &&
        t2.ok && slice_all_digits(buf, at + t2.s, t2.n) &&
        t4.ok && t4.n = 64 && slice_all_hex(buf, at + t4.s, t4.n)
    in
      if ~(basic_ok) then
        FrameStep_tail(corrupt_tail("bad header", seq, at))
      else let
        val parsed_len = parse_u64_slice(buf, at + t2.s, t2.n)
      in
        if ~(parsed_len.ok) then
          FrameStep_tail(corrupt_tail("bad length", seq, at))
        else let
          val sha = frame_ascii_slice_string(buf, at + t4.s, t4.n)
          val start = nl + 1
          val trailer_len = ulit(70)
          val start_u = ulit(start)
          val len = parsed_len.v
          val body_end = uadd(start_u, len)
          val overflow1 = ugt(len, usub(max_ulint(), start_u))
          val overflow2 = ~(overflow1) && ugt(body_end, usub(max_ulint(), trailer_len))
          val end_u = uadd(body_end, trailer_len)
          val raw_u = ulit(n)
        in
          if overflow1 || overflow2 then
            FrameStep_tail(corrupt_tail("length overflow", seq, at))
          else if ugt(end_u, raw_u) then let
            val trailer = trailer_build(sha)
            val marker = marker_build(sha)
            val marker_len = 69
            val found_marker = let
              var p: int = start
              var found: bool = false
              val mlen = sz2i(string0_length(marker))
            in
              while (~found && p + mlen <= n) {
                val () = if buf_match_string(buf, p, marker, mlen) then found := true else ()
                val () = p := p + 1
              };
              found
            end
          in
            if ugt(body_end, raw_u) || ueq(body_end, raw_u) then
              (if found_marker then
                 FrameStep_tail(corrupt_tail("length contradicts a complete trailer", seq, at))
               else
                 FrameStep_tail(torn_tail(seq, at)))
            else let
              val body_end_i = int_of_ulint(body_end)
              val avail = n - body_end_i
              val tlen = sz2i(string0_length(trailer))
              val prefix_ok = let
                val tsbf = $SBF.stringbuf_make_nil(80)
                val _ = $SBF.stringbuf_insert_string(tsbf, trailer)
                val r = buf_match_sbf(buf, body_end_i, tsbf, avail)
                val () = $SBF.stringbuf_free(tsbf)
              in
                r
              end
              val dig = frame_digest(layout, seq, 0, "", "", "", "", "", prev, buf, start, body_end_i - start)
            in
              if ~(prefix_ok) || dig != sha then
                FrameStep_tail(corrupt_tail("damaged record before an unfinished trailer", seq, at))
              else
                FrameStep_tail(torn_tail(seq, at))
            end
          end else let
            val body_end_i = int_of_ulint(body_end)
            val end_i = int_of_ulint(end_u)
            val trailer = trailer_build(sha)
            val tsbf = $SBF.stringbuf_make_nil(80)
            val _ = $SBF.stringbuf_insert_string(tsbf, trailer)
            val trailer_ok = buf_match_sbf(buf, body_end_i, tsbf, 70)
            val () = $SBF.stringbuf_free(tsbf)
            val dig = frame_digest(layout, seq, 0, "", "", "", "", "", prev, buf, start, body_end_i - start)
          in
            if ~(trailer_ok) then
              FrameStep_tail(corrupt_tail("trailer mismatch", seq, at))
            else if dig != sha then
              FrameStep_tail(corrupt_tail("SHA-256 mismatch", seq, at))
            else let
              val frame = @{
                seq = seq, meta_count = 0,
                m0 = "", m1 = "", m2 = "", m3 = "", m4 = "",
                pstart = start, plen = body_end_i - start, sha = sha
              }
            in
              FrameStep_frame(frame, end_i)
            end
          end
        end
      end
    end else let
      (* HLOG1 layout *)
      val ok = header_ok(layout, buf, at, hlen, seq, prev, false)
    in
      if ~(ok) then
        FrameStep_tail(corrupt_tail("bad header", seq, at))
      else let
        val t2 = token_get(buf, at, hlen, 0, 2)
        val t3 = token_get(buf, at, hlen, 0, 3)
        val t4 = token_get(buf, at, hlen, 0, 4)
        val t5 = token_get(buf, at, hlen, 0, 5)
        val t6 = token_get(buf, at, hlen, 0, 6)
        val tlen = token_get(buf, at, hlen, 0, 7)
        val tsha = token_get(buf, at, hlen, 0, 9)
        val m0 = frame_ascii_slice_string(buf, at + t2.s, t2.n)
        val m1 = frame_ascii_slice_string(buf, at + t3.s, t3.n)
        val m2 = frame_ascii_slice_string(buf, at + t4.s, t4.n)
        val m3 = frame_ascii_slice_string(buf, at + t5.s, t5.n)
        val m4 = frame_ascii_slice_string(buf, at + t6.s, t6.n)
        val parsed_len = parse_u64_slice(buf, at + tlen.s, tlen.n)
      in
        if ~(parsed_len.ok) then
          FrameStep_tail(corrupt_tail("bad length", seq, at))
        else let
          val sha = frame_ascii_slice_string(buf, at + tsha.s, tsha.n)
          val start = nl + 1
          val trailer_len = ulit(70)
          val start_u = ulit(start)
          val len = parsed_len.v
          val body_end = uadd(start_u, len)
          val overflow1 = ugt(len, usub(max_ulint(), start_u))
          val overflow2 = ~(overflow1) && ugt(body_end, usub(max_ulint(), trailer_len))
          val end_u = uadd(body_end, trailer_len)
          val raw_u = ulit(n)
        in
          if overflow1 || overflow2 then
            FrameStep_tail(corrupt_tail("length overflow", seq, at))
          else if ugt(end_u, raw_u) then let
            val trailer = trailer_build(sha)
            val marker = marker_build(sha)
            val found_marker = let
              var p: int = start
              var found: bool = false
              val mlen = sz2i(string0_length(marker))
            in
              while (~found && p + mlen <= n) {
                val () = if buf_match_string(buf, p, marker, mlen) then found := true else ()
                val () = p := p + 1
              };
              found
            end
          in
            if ugt(body_end, raw_u) || ueq(body_end, raw_u) then
              (if found_marker then
                 FrameStep_tail(corrupt_tail("length contradicts a complete trailer", seq, at))
               else
                 FrameStep_tail(torn_tail(seq, at)))
            else let
              val body_end_i = int_of_ulint(body_end)
              val avail = n - body_end_i
              val tsbf = $SBF.stringbuf_make_nil(80)
              val _ = $SBF.stringbuf_insert_string(tsbf, trailer)
              val prefix_ok = buf_match_sbf(buf, body_end_i, tsbf, avail)
              val () = $SBF.stringbuf_free(tsbf)
              val dig = frame_digest(layout, seq, 5, m0, m1, m2, m3, m4, prev, buf, start, body_end_i - start)
            in
              if ~(prefix_ok) || dig != sha then
                FrameStep_tail(corrupt_tail("damaged record before an unfinished trailer", seq, at))
              else
                FrameStep_tail(torn_tail(seq, at))
            end
          end else let
            val body_end_i = int_of_ulint(body_end)
            val end_i = int_of_ulint(end_u)
            val trailer = trailer_build(sha)
            val tsbf = $SBF.stringbuf_make_nil(80)
            val _ = $SBF.stringbuf_insert_string(tsbf, trailer)
            val trailer_ok = buf_match_sbf(buf, body_end_i, tsbf, 70)
            val () = $SBF.stringbuf_free(tsbf)
            val dig = frame_digest(layout, seq, 5, m0, m1, m2, m3, m4, prev, buf, start, body_end_i - start)
          in
            if ~(trailer_ok) then
              FrameStep_tail(corrupt_tail("trailer mismatch", seq, at))
            else if dig != sha then
              FrameStep_tail(corrupt_tail("SHA-256 mismatch", seq, at))
            else let
              val frame = @{
                seq = seq, meta_count = 5,
                m0 = m0, m1 = m1, m2 = m2, m3 = m3, m4 = m4,
                pstart = start, plen = body_end_i - start, sha = sha
              }
            in
              FrameStep_frame(frame, end_i)
            end
          end
        end
      end
    end
  end
end

fun rev_frames(xs: List0(Frame)): List0(Frame) =
  case xs of
  | list_nil () => list_nil ()
  | list_cons(x, rest) => let
      fun append(xs2: List0(Frame)): List0(Frame) =
        case xs2 of
        | list_nil () => list_cons(x, list_nil ())
        | list_cons(y, ys) => list_cons(y, append(ys))
    in
      append(rev_frames(rest))
    end

implement frame_parse_after(layout, buf, seq, prev) = let
  val n = buf_len(buf)
  var at: int = 0
  var cur_seq: ulint = uadd(seq, ulit(1))
  var cur_prev: string = prev
  var frames: List0(Frame) = list_nil ()
  var tail: FrameTail = FrameTail_clean
  var go: bool = true
in
  while (go && at < n) {
    val step = frame_read_one(layout, buf, at, cur_seq, cur_prev)
    val () = case step of
    | FrameStep_frame(f, next) => let
        val () = frames := list_cons(f, frames)
        val () = at := next
        val () = cur_prev := f.sha
        val () = cur_seq := uadd(cur_seq, ulit(1))
      in
        ()
      end
    | FrameStep_tail(t) => let
        val () = tail := t
        val () = go := false
      in
        ()
      end
  };
  @{ frames = rev_frames(frames), taken = ulit(at), tail = tail }
end

implement frame_parse(layout, buf) =
  frame_parse_after(layout, buf, ulit(0), frame_genesis())

fn write_all_file(out: FILEref, s: string, n: int): int = let
  val w = c_fwrite(s, 1, n, out)
in
  if g0int_eq_int(w, n) then 0 else 1
end

fun read_file_impl(path: string, err: !$SBF.stringbuf): $SBF.stringbuf = let
  val sbf = $SBF.stringbuf_make_nil(4096)
in
  if test_file_isreg(path) != 1 then let
    val () = err_append(err, "not a regular file")
  in
    sbf
  end else let
    val opt = fileref_open_opt(path, file_mode_r)
  in
    case opt of
    | ~Some_vt(f) => let
        var go: bool = true
        val () = while (go) {
          val n0 = sz2i($SBF.stringbuf_get_size(sbf))
          val c0 = sz2i($SBF.stringbuf_get_capacity(sbf))
          val () = if n0 >= c0 then let
            val _ = $SBF.stringbuf_reset_capacity(sbf, g1uint_succ_size(g1ofg0_uint(g0int2uint_int_size(c0 * 2))))
          in () end else ()
          val n = $SBF.stringbuf_insert_fread(sbf, f, c0 - n0)
          val () = if n <= 0 then go := false else ()
        }
        val () = fileref_close(f)
      in
        sbf
      end
    | ~None_vt() => let
        val () = err_append(err, "open failed")
      in
        sbf
      end
  end
end

implement frame_read_file(path, err) = read_file_impl(path, err)

fn durable_sync_fd(fd: int): int =
  if c_fcntl3(fd, F_FULLFSYNC, 0) = 0 then 0 else c_fsync(fd)

implement frame_file_sync_dir(dir, err) = let
  val opt = fileref_open_opt(dir, file_mode_r)
in
  case opt of
  | ~Some_vt(f) => let
      val fd = c_fileno(f)
      val rc = durable_sync_fd(fd)
      val () = fileref_close(f)
      val () = if rc != 0 then err_append(err, "sync directory failed") else ()
    in
      if rc = 0 then 0 else 1
    end
  | ~None_vt() => let
      val () = err_append(err, "open directory failed")
    in
      1
    end
end

fn path_join(a: string, b: string): string = let
  val sbf = $SBF.stringbuf_make_nil(64)
  val _ = $SBF.stringbuf_insert_string(sbf, a)
  val na = sz2i($SBF.stringbuf_get_size(sbf))
  val () =
    if na > 0 && byte_at(sbf, na - 1) = 47 then ()
    else let val _ = $SBF.stringbuf_insert_string(sbf, "/") in () end
  val _ = $SBF.stringbuf_insert_string(sbf, b)
in
  sbf_take_string(sbf)
end

implement frame_verify_blob(base_dir, expected_sha, expected_len, err) = let
  val sha_len = sz2i(string0_length(expected_sha))
  val sha_valid = sha_len = 64 && slice_all_hex_of_string(expected_sha)
in
  if ~(sha_valid) then let
    val () = err_append(err, "invalid blob sha256: ")
    val () = err_append(err, expected_sha)
    val empty = $SBF.stringbuf_make_nil(1)
  in
    empty
  end else let
    val path = path_join(path_join(base_dir, "blobs"), expected_sha)
    val tmp_err = $SBF.stringbuf_make_nil(64)
    val blob = frame_read_file(path, tmp_err)
    val en = sz2i($SBF.stringbuf_get_size(tmp_err))
  in
    if en > 0 then let
      val es = sbf_take_string(tmp_err)
      val () = err_append(err, "dangling blob ")
      val () = err_append(err, expected_sha)
      val () = err_append(err, ": ")
      val () = err_append(err, es)
      val () = $SBF.stringbuf_free(blob)
      val empty = $SBF.stringbuf_make_nil(1)
    in
      empty
    end else let
      val () = $SBF.stringbuf_free(tmp_err)
      val actual = sz2i($SBF.stringbuf_get_size(blob))
      val actual_u = ulit(actual)
    in
      if ~(ueq(actual_u, expected_len)) then let
        val () = err_append(err, "blob length mismatch for ")
        val () = err_append(err, expected_sha)
        val () = err_append(err, ": expected ")
        val () = err_append(err, frame_ulint_to_string(expected_len))
        val () = err_append(err, ", got ")
        val () = err_append(err, frame_ulint_to_string(actual_u))
        val () = $SBF.stringbuf_free(blob)
        val empty = $SBF.stringbuf_make_nil(1)
      in
        empty
      end else let
        val digest = $SHA.sha256_hex_buf(blob, 0, actual)
      in
        if digest != expected_sha then let
          val () = err_append(err, "blob digest mismatch: expected ")
          val () = err_append(err, expected_sha)
          val () = err_append(err, ", got ")
          val () = err_append(err, digest)
          val () = $SBF.stringbuf_free(blob)
          val empty = $SBF.stringbuf_make_nil(1)
        in
          empty
        end else blob
      end
    end
  end
end

implement frame_append_file(path, layout, seq, prev, payload, err) = let
  val plen = sz2i($SBF.stringbuf_get_size(payload))
  val sha = frame_digest(layout, seq, 0, "", "", "", "", "", prev, payload, 0, plen)
  val hsb = $SBF.stringbuf_make_nil(256)
  val _ = $SBF.stringbuf_insert_string(hsb, layout)
  val _ = $SBF.stringbuf_insert_string(hsb, " ")
  val _ = $SBF.stringbuf_insert_string(hsb, frame_ulint_to_string(seq))
  val _ = $SBF.stringbuf_insert_string(hsb, " ")
  val _ = $SBF.stringbuf_insert_string(hsb, frame_ulint_to_string(ulit(plen)))
  val _ = $SBF.stringbuf_insert_string(hsb, " ")
  val _ = $SBF.stringbuf_insert_string(hsb, prev)
  val _ = $SBF.stringbuf_insert_string(hsb, " ")
  val _ = $SBF.stringbuf_insert_string(hsb, sha)
  val _ = $SBF.stringbuf_insert_string(hsb, "\n")
  val header = sbf_take_string(hsb)
  val trailer = trailer_build(sha)
  val payload_sp = $SBF.stringbuf_takeout_all(payload)
  val () = $SBF.stringbuf_free(payload)
  val payload_s = g0ofg1_string(strptr2string(payload_sp))
in
  if test_file_exists(path) && test_file_isreg(path) != 1 then let
    val () = err_append(err, "not a regular file")
    val empty = $SBF.stringbuf_make_nil(1)
    val () = $SBF.stringbuf_free(empty)
  in
    ""
  end else let
    val opt = fileref_open_opt(path, file_mode_a)
  in
    case opt of
    | ~Some_vt(f) => let
        val hlen = sz2i(string0_length(header))
        val tlen = sz2i(string0_length(trailer))
        val rc1 = write_all_file(f, header, hlen)
        val rc2 = if izero(rc1) then write_all_file(f, payload_s, plen) else rc1
        val rc3 = if izero(rc2) then write_all_file(f, trailer, tlen) else rc2
        val () = if izero(rc3) then let val _ = c_fflush(f) in () end else ()
        val fd = c_fileno(f)
        val sync_rc = if izero(rc3) then durable_sync_fd(fd) else rc3
        val () = fileref_close(f)
        val () = if ~izero(sync_rc) then err_append(err, "write record failed") else ()
      in
        if izero(sync_rc) then sha else ""
      end
    | ~None_vt() => let
        val () = err_append(err, "open failed")
      in
        ""
      end
  end
end

implement frame_repair_torn_tail(path, layout, err) = let
  val raw = frame_read_file(path, err)
  val en = sz2i($SBF.stringbuf_get_size(err))
in
  if en > 0 then let
    val () = $SBF.stringbuf_free(raw)
  in
    ulit(0)
  end else let
    val parsed = frame_parse(layout, raw)
    val raw_len = buf_len(raw)
    val off = frame_tail_offset(parsed.tail)
    val kind = frame_tail_kind(parsed.tail)
  in
    if kind = "clean" then let
      val () = $SBF.stringbuf_free(raw)
    in
      ulit(0)
    end else if kind = "corrupt" then let
      val detail = frame_tail_detail(parsed.tail)
      val () = err_append(err, "refused_corruption: ")
      val () = err_append(err, detail)
      val () = $SBF.stringbuf_free(raw)
    in
      ulit(0)
    end else let
      val off_i = int_of_ulint(off)
      val opt = fileref_open_opt(path, file_mode_rr)
    in
      case opt of
      | ~Some_vt(f) => let
          val fd = c_fileno(f)
          val rc = c_ftruncate(fd, off_i)
          val src = if izero(rc) then durable_sync_fd(fd) else rc
          val () = fileref_close(f)
          val () = $SBF.stringbuf_free(raw)
          val () = if ~izero(src) then err_append(err, "truncate failed") else ()
        in
          if izero(src) then usub(ulit(raw_len), off) else ulit(0)
        end
      | ~None_vt() => let
          val () = err_append(err, "open for repair failed")
          val () = $SBF.stringbuf_free(raw)
        in
          ulit(0)
        end
    end
  end
end
