#define ATS_DYNLOADFLAG 0
#include "share/atspre_staload.hats"

staload "./text.sats"
staload SBF = "libats/SATS/stringbuf.sats"
staload _ = "libats/DATS/stringbuf.dats"

(* UTF-8 byte access with the string length carried as a dependent index.
   The bounds check is explicit so no unsafe cast or fabricated proof is
   needed to call string_get_at. *)
fun text_byte_at
  {n:int | n >= 0}
  (s: string(n), ni: int(n), at: int): int = let
  val ai = g1ofg0_int(at)
in
  if ai < 0 then ~1
  else if ai >= ni then ~1
  else char2u2i(string_get_at(s, ai))
end

fun text_is_cont (b: int): bool =
  b >= 0x80 && b <= 0xBF

(* ATS leaves the type of a literal in a bound if-expression open in some
   contexts. Selecting through a typed helper keeps arithmetic unambiguous. *)
fun text_choose_int (cond: bool, a: int, b: int): int =
  if cond then a else b

(* Decode one scalar value at byte offset [at]. Invalid sequences return
   (~1, 1), so the caller advances by one byte. Offsets outside the string
   return (~1, 0) because there is no byte to consume. *)
fun text_decode_str
  {n:int | n >= 0}
  (s: string(n), ni: int(n), at: int): (int, int) =
  if at < 0 then (~1, 0)
  else if at >= ni then (~1, 0)
  else let
    val b0 = text_byte_at(s, ni, at)
  in
    if b0 < 0x80 then (b0, 1)
    else if b0 >= 0xC2 && b0 <= 0xDF then let
      val b1 = text_byte_at(s, ni, at + 1)
    in
      if text_is_cont(b1)
        then ((b0 - 0xC0) * 64 + (b1 - 0x80), 2)
        else (~1, 1)
    end
    else if b0 = 0xE0 then let
      val b1 = text_byte_at(s, ni, at + 1)
      val b2 = text_byte_at(s, ni, at + 2)
    in
      if b1 >= 0xA0 && b1 <= 0xBF && text_is_cont(b2)
        then ((b0 - 0xE0) * 4096 + (b1 - 0x80) * 64 + (b2 - 0x80), 3)
        else (~1, 1)
    end
    else if b0 >= 0xE1 && b0 <= 0xEC then let
      val b1 = text_byte_at(s, ni, at + 1)
      val b2 = text_byte_at(s, ni, at + 2)
    in
      if text_is_cont(b1) && text_is_cont(b2)
        then ((b0 - 0xE0) * 4096 + (b1 - 0x80) * 64 + (b2 - 0x80), 3)
        else (~1, 1)
    end
    else if b0 = 0xED then let
      val b1 = text_byte_at(s, ni, at + 1)
      val b2 = text_byte_at(s, ni, at + 2)
    in
      if b1 >= 0x80 && b1 <= 0x9F && text_is_cont(b2)
        then ((b0 - 0xE0) * 4096 + (b1 - 0x80) * 64 + (b2 - 0x80), 3)
        else (~1, 1)
    end
    else if b0 >= 0xEE && b0 <= 0xEF then let
      val b1 = text_byte_at(s, ni, at + 1)
      val b2 = text_byte_at(s, ni, at + 2)
    in
      if text_is_cont(b1) && text_is_cont(b2)
        then ((b0 - 0xE0) * 4096 + (b1 - 0x80) * 64 + (b2 - 0x80), 3)
        else (~1, 1)
    end
    else if b0 = 0xF0 then let
      val b1 = text_byte_at(s, ni, at + 1)
      val b2 = text_byte_at(s, ni, at + 2)
      val b3 = text_byte_at(s, ni, at + 3)
    in
      if b1 >= 0x90 && b1 <= 0xBF && text_is_cont(b2) && text_is_cont(b3)
        then ((b0 - 0xF0) * 262144 + (b1 - 0x80) * 4096
              + (b2 - 0x80) * 64 + (b3 - 0x80), 4)
        else (~1, 1)
    end
    else if b0 >= 0xF1 && b0 <= 0xF3 then let
      val b1 = text_byte_at(s, ni, at + 1)
      val b2 = text_byte_at(s, ni, at + 2)
      val b3 = text_byte_at(s, ni, at + 3)
    in
      if text_is_cont(b1) && text_is_cont(b2) && text_is_cont(b3)
        then ((b0 - 0xF0) * 262144 + (b1 - 0x80) * 4096
              + (b2 - 0x80) * 64 + (b3 - 0x80), 4)
        else (~1, 1)
    end
    else if b0 = 0xF4 then let
      val b1 = text_byte_at(s, ni, at + 1)
      val b2 = text_byte_at(s, ni, at + 2)
      val b3 = text_byte_at(s, ni, at + 3)
    in
      if b1 >= 0x80 && b1 <= 0x8F && text_is_cont(b2) && text_is_cont(b3)
        then ((b0 - 0xF0) * 262144 + (b1 - 0x80) * 4096
              + (b2 - 0x80) * 64 + (b3 - 0x80), 4)
        else (~1, 1)
    end
    else (~1, 1)
  end

implement text_decode_at (text, at, len) = let
  val s = g1ofg0_string(text)
  val n = string1_length(s)
  val ni = sz2i(n)
  val (cp, ln) = text_decode_str(s, ni, at)
  val () = len := ln
in
  cp
end

(* Append one byte. UTF-8 bytes and ASCII text bytes are never NUL, so the
   standard runtime check for charNZ cannot fail for our callers. *)
fun text_emit_byte (out: !$SBF.stringbuf, b: int): void = let
  val c = checkast_charNZ(int2char0(b), "text: zero byte in output")
  val _ = $SBF.stringbuf_insert_char(out, c)
in end

fun text_emit_spaces (out: !$SBF.stringbuf, count: int): void =
  if count <= 0 then ()
  else let
    val () = text_emit_byte(out, 0x20)
  in
    text_emit_spaces(out, count - 1)
  end

(* Encode one scalar value as UTF-8. Invalid scalar values become U+FFFD. *)
fun text_emit_utf8 (out: !$SBF.stringbuf, cp: int): void =
  if cp <= 0 || cp > 0x10FFFF || (cp >= 0xD800 && cp <= 0xDFFF) then
    text_emit_utf8(out, 0xFFFD)
  else if cp <= 0x7F then
    text_emit_byte(out, cp)
  else if cp <= 0x7FF then let
    val b0 = 0xC0 + cp / 64
    val b1 = 0x80 + cp % 64
    val () = text_emit_byte(out, b0)
  in
    text_emit_byte(out, b1)
  end
  else if cp <= 0xFFFF then let
    val b0 = 0xE0 + cp / 4096
    val b1 = 0x80 + (cp / 64) % 64
    val b2 = 0x80 + cp % 64
    val () = text_emit_byte(out, b0)
    val () = text_emit_byte(out, b1)
  in
    text_emit_byte(out, b2)
  end
  else let
    val b0 = 0xF0 + cp / 262144
    val b1 = 0x80 + (cp / 4096) % 64
    val b2 = 0x80 + (cp / 64) % 64
    val b3 = 0x80 + cp % 64
    val () = text_emit_byte(out, b0)
    val () = text_emit_byte(out, b1)
    val () = text_emit_byte(out, b2)
  in
    text_emit_byte(out, b3)
  end

fun text_is_control (cp: int): bool =
  (cp >= 0x00 && cp <= 0x1F) || (cp >= 0x7F && cp <= 0x9F)

fun text_is_whitespace (cp: int): bool =
  cp = 0x09 || cp = 0x0A || cp = 0x0B || cp = 0x0C || cp = 0x0D
  || cp = 0x20 || cp = 0x85 || cp = 0xA0 || cp = 0x1680
  || (cp >= 0x2000 && cp <= 0x200A)
  || cp = 0x2028 || cp = 0x2029 || cp = 0x202F
  || cp = 0x205F || cp = 0x3000

(* Sanitisation rule from shared/src/text.rs. Newline and tab are retained;
   other controls, line/paragraph separators and bidi controls become U+FFFD. *)
fun text_sanitize_cp (cp: int): int =
  if cp = 0x0A || cp = 0x09 then cp
  else if text_is_control(cp)
    || cp = 0x061C || cp = 0x2028 || cp = 0x2029
    || cp = 0x200E || cp = 0x200F
    || (cp >= 0x202A && cp <= 0x202E)
    || (cp >= 0x2066 && cp <= 0x2069)
    then 0xFFFD
  else cp

fun text_sanitize_loop
  {n:int | n >= 0}
  (s: string(n), ni: int(n), out: !$SBF.stringbuf, i: int): void =
  if i >= ni then ()
  else let
    val (cp, ln) = text_decode_str(s, ni, i)
  in
    if cp < 0 then let
      val () = text_emit_utf8(out, 0xFFFD)
    in
      text_sanitize_loop(s, ni, out, i + 1)
    end
    else let
      val c = text_sanitize_cp(cp)
      val () = text_emit_utf8(out, c)
    in
      text_sanitize_loop(s, ni, out, i + ln)
    end
  end

implement text_sanitize (text) = let
  val s = g1ofg0_string(text)
  val n = string1_length(s)
  val ni = sz2i(n)
  val out = $SBF.stringbuf_make_nil(16)
  val () = text_sanitize_loop(s, ni, out, 0)
  val sp = $SBF.stringbuf_getfree_strptr(out)
in
  g0ofg1_string(strptr2string(sp))
end

fun text_single_line_word
  {n:int | n >= 0}
  (s: string(n), ni: int(n), out: !$SBF.stringbuf,
   i: int, step: int, count: int, c: int): void =
  if count < 2000 then let
    val () = text_emit_utf8(out, c)
  in
    text_single_line_loop(s, ni, out, i + step, count + 1,
                          true, false)
  end else ()

and text_single_line_loop
  {n:int | n >= 0}
  (s: string(n), ni: int(n), out: !$SBF.stringbuf,
   i: int, count: int, started: bool, pending: bool): void =
  if i >= ni || count >= 2000 then ()
  else let
    val (cp, ln) = text_decode_str(s, ni, i)
    val c = text_choose_int(cp < 0, 0xFFFD, text_sanitize_cp(cp))
    val step = text_choose_int(cp < 0, 1, ln)
  in
    if text_is_whitespace(c) then
      text_single_line_loop(s, ni, out, i + step, count,
                           started, started)
    else if pending && count < 2000 then let
      val () = text_emit_byte(out, 0x20)
    in
      text_single_line_word(s, ni, out, i, step, count + 1, c)
    end
    else
      text_single_line_word(s, ni, out, i, step, count, c)
  end

implement text_single_line (text) = let
  val s = g1ofg0_string(text)
  val n = string1_length(s)
  val ni = sz2i(n)
  val out = $SBF.stringbuf_make_nil(16)
  val () = text_single_line_loop(s, ni, out, 0, 0, false, false)
  val sp = $SBF.stringbuf_getfree_strptr(out)
in
  g0ofg1_string(strptr2string(sp))
end

implement text_char_width (cp) =
  if cp < 0 || cp > 0x10FFFF || (cp >= 0xD800 && cp <= 0xDFFF) then 0
  else if text_is_control(cp) then 0
  else if (cp >= 0x0300 && cp <= 0x036F)
       || (cp >= 0x1AB0 && cp <= 0x1AFF)
       || (cp >= 0x1DC0 && cp <= 0x1DFF)
       || (cp >= 0x20D0 && cp <= 0x20FF)
       || (cp >= 0xFE20 && cp <= 0xFE2F)
       || (cp >= 0x200B && cp <= 0x200F)
       || (cp >= 0xFE00 && cp <= 0xFE0F)
       || cp = 0xFEFF
    then 0
  else if (cp >= 0x1100 && cp <= 0x115F)
       || (cp >= 0x2E80 && cp <= 0xA4CF)
       || (cp >= 0xAC00 && cp <= 0xD7A3)
       || (cp >= 0xF900 && cp <= 0xFAFF)
       || (cp >= 0xFE10 && cp <= 0xFE6F)
       || (cp >= 0xFF00 && cp <= 0xFF60)
       || (cp >= 0xFFE0 && cp <= 0xFFE6)
       || (cp >= 0x20000 && cp <= 0x3FFFD)
       || (cp >= 0x1F300 && cp <= 0x1FAFF)
    then 2
  else 1

fun text_display_width_loop
  {n:int | n >= 0}
  (s: string(n), ni: int(n), i: int, acc: int): int =
  if i >= ni then acc
  else let
    val (cp, ln) = text_decode_str(s, ni, i)
  in
    if cp < 0 then
      (* An invalid byte is rendered as one replacement cell. *)
      text_display_width_loop(s, ni, i + 1, acc + 1)
    else
      text_display_width_loop(s, ni, i + ln,
                             acc + text_char_width(cp))
  end

implement text_display_width (text) = let
  val s = g1ofg0_string(text)
  val n = string1_length(s)
  val ni = sz2i(n)
in
  text_display_width_loop(s, ni, 0, 0)
end

implement text_pad_right (text, width) = let
  val current = text_display_width(text)
in
  if current >= width then text
  else let
    val out = $SBF.stringbuf_make_nil(16)
    val _ = $SBF.stringbuf_insert_string(out, text)
    val () = text_emit_spaces(out, width - current)
    val sp = $SBF.stringbuf_getfree_strptr(out)
  in
    g0ofg1_string(strptr2string(sp))
  end
end

implement text_pad_left (text, width) = let
  val current = text_display_width(text)
in
  if current >= width then text
  else let
    val out = $SBF.stringbuf_make_nil(16)
    val () = text_emit_spaces(out, width - current)
    val _ = $SBF.stringbuf_insert_string(out, text)
    val sp = $SBF.stringbuf_getfree_strptr(out)
  in
    g0ofg1_string(strptr2string(sp))
  end
end

fun text_truncate_loop
  {n:int | n >= 0}
  (s: string(n), ni: int(n), out: !$SBF.stringbuf,
   i: int, used: int, limit: int): void =
  if i >= ni then ()
  else let
    val (cp, ln) = text_decode_str(s, ni, i)
    val w = text_choose_int(cp < 0, 1, text_char_width(cp))
  in
    if used + w > limit then ()
    else if cp < 0 then let
      val () = text_emit_utf8(out, 0xFFFD)
    in
      text_truncate_loop(s, ni, out, i + 1, used + w, limit)
    end
    else let
      val () = text_emit_utf8(out, cp)
    in
      text_truncate_loop(s, ni, out, i + ln, used + w, limit)
    end
  end

implement text_truncate_width (text, max) = let
  val total = text_display_width(text)
in
  if total <= max then text
  else if max <= 0 then ""
  else let
    val s = g1ofg0_string(text)
    val n = string1_length(s)
    val ni = sz2i(n)
    val limit = max - 1
    val out = $SBF.stringbuf_make_nil(16)
    val () = text_truncate_loop(s, ni, out, 0, 0, limit)
    val () = text_emit_utf8(out, 0x2026)
    val sp = $SBF.stringbuf_getfree_strptr(out)
  in
    g0ofg1_string(strptr2string(sp))
  end
end

fun text_wrap_place
  (out: !$SBF.stringbuf, cp: int, w: int,
   column: int, width: int): int =
  if w > 0 && column > 0 && column + w > width then let
    val () = text_emit_byte(out, 0x0A)
    val () = text_emit_utf8(out, cp)
  in
    w
  end else let
    val () = text_emit_utf8(out, cp)
  in
    column + w
  end

fun text_wrap_loop
  {n:int | n >= 0}
  (s: string(n), ni: int(n), out: !$SBF.stringbuf,
   i: int, column: int, width: int): void =
  if i >= ni then ()
  else let
    val (cp, ln) = text_decode_str(s, ni, i)
  in
    if cp = 0x0A then let
      val () = text_emit_byte(out, 0x0A)
    in
      text_wrap_loop(s, ni, out, i + ln, 0, width)
    end
    else if cp < 0 then let
      val column1 = text_wrap_place(out, 0xFFFD, 1, column, width)
    in
      text_wrap_loop(s, ni, out, i + 1, column1, width)
    end
    else let
      val w = text_char_width(cp)
      val column1 = text_wrap_place(out, cp, w, column, width)
    in
      text_wrap_loop(s, ni, out, i + ln, column1, width)
    end
  end

implement text_wrap (text, width) =
  if width <= 0 then text
  else let
    val s = g1ofg0_string(text)
    val n = string1_length(s)
    val ni = sz2i(n)
    val out = $SBF.stringbuf_make_nil(16)
    val () = text_wrap_loop(s, ni, out, 0, 0, width)
    val sp = $SBF.stringbuf_getfree_strptr(out)
  in
    g0ofg1_string(strptr2string(sp))
  end

(* CSI: ESC [ parameter-bytes intermediate-bytes final-byte. *)
fun text_csi_intermediates
  {n:int | n >= 0}
  (s: string(n), ni: int(n), j: int): int =
  if j >= ni then j
  else let
    val b = text_byte_at(s, ni, j)
  in
    if b >= 0x20 && b <= 0x2F then
      text_csi_intermediates(s, ni, j + 1)
    else if b >= 0x40 && b <= 0x7E then j + 1
    else j
  end

fun text_csi_params
  {n:int | n >= 0}
  (s: string(n), ni: int(n), j: int): int =
  if j >= ni then j
  else let
    val b = text_byte_at(s, ni, j)
  in
    if b >= 0x30 && b <= 0x3F then
      text_csi_params(s, ni, j + 1)
    else
      text_csi_intermediates(s, ni, j)
  end

(* OSC: ESC ] payload terminated by BEL or ST (ESC \). An unterminated OSC
   consumes the remainder of the input so it cannot reach the terminal. *)
fun text_osc_end
  {n:int | n >= 0}
  (s: string(n), ni: int(n), j: int): int =
  if j >= ni then ni
  else let
    val b = text_byte_at(s, ni, j)
  in
    if b = 0x07 then j + 1
    else if b = 0x1B
      && j + 1 < ni
      && text_byte_at(s, ni, j + 1) = 0x5C then j + 2
    else text_osc_end(s, ni, j + 1)
  end

fun text_strip_ansi_loop
  {n:int | n >= 0}
  (s: string(n), ni: int(n), out: !$SBF.stringbuf, i: int): void =
  if i >= ni then ()
  else let
    val b = text_byte_at(s, ni, i)
  in
    if b = 0x1B then let
      val next = text_byte_at(s, ni, i + 1)
    in
      if next = 0x5B then
        text_strip_ansi_loop(s, ni, out,
                            text_csi_params(s, ni, i + 2))
      else if next = 0x5D then
        text_strip_ansi_loop(s, ni, out,
                            text_osc_end(s, ni, i + 2))
      else let
        val () = text_emit_utf8(out, 0xFFFD)
      in
        text_strip_ansi_loop(s, ni, out, i + 1)
      end
    end
    else let
      val (cp, ln) = text_decode_str(s, ni, i)
    in
      if cp < 0 then let
        val () = text_emit_utf8(out, 0xFFFD)
      in
        text_strip_ansi_loop(s, ni, out, i + 1)
      end
      else let
        val c = text_sanitize_cp(cp)
        val () = text_emit_utf8(out, c)
      in
        text_strip_ansi_loop(s, ni, out, i + ln)
      end
    end
  end

implement text_strip_ansi (text) = let
  val s = g1ofg0_string(text)
  val n = string1_length(s)
  val ni = sz2i(n)
  val out = $SBF.stringbuf_make_nil(16)
  val () = text_strip_ansi_loop(s, ni, out, 0)
  val sp = $SBF.stringbuf_getfree_strptr(out)
in
  g0ofg1_string(strptr2string(sp))
end
